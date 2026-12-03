# 16. Using it with Vue.js (or any frontend)

fornthulani only speaks JSON, so any frontend works: Vue, React, Svelte,
Angular, a mobile app, or another server. This chapter uses **Vue 3 +
Vite + Pinia + axios**, but the ideas are the same everywhere.

```
 browser (Vue, port 5173)  --- JSON + Bearer token --->  fornthulani API (port 8080)
```

## 16.1 Allow the frontend origin (CORS)

Browsers block calls to another origin unless the API allows it. Open
`fornthulani.toml`:

```toml
[cors]
allowed_origins = ["http://localhost:5173"]          # Vite dev server
```

In production, list the real address(es) only:

```bash
CORS_ALLOWED_ORIGINS=https://app.example.com,https://admin.example.com
```

What the CORS plugin does for you:

- answers the browser's `OPTIONS` preflight;
- allows the `Content-Type` and `Authorization` request headers;
- exposes `X-Request-Id` and `Content-Disposition` to JavaScript;
- never allows credentials together with `"*"`.

An empty list means CORS is off, which is right for APIs that are only
called by servers or mobile apps.

Tip: in development you can also skip CORS completely with a Vite proxy:

```js
// vite.config.js
export default {
  server: { proxy: { '/api': { target: 'http://localhost:8080', rewrite: p => p.replace(/^\/api/, '') } } },
}
```

## 16.2 Create the Vue project

```bash
npm create vue@latest shop-web      # choose: Pinia = yes, Router = yes
cd shop-web
npm install axios
echo "VITE_API_URL=http://localhost:8080" > .env.development
npm run dev
```

## 16.3 One axios instance for the whole app

`src/api.js`:

```js
import axios from 'axios'
import { useAuth } from './stores/auth'
import router from './router'

const api = axios.create({
  baseURL: import.meta.env.VITE_API_URL,
  headers: { Accept: 'application/json' },
})

// Send the token on every request.
api.interceptors.request.use((config) => {
  const auth = useAuth()
  if (auth.token) config.headers.Authorization = `Bearer ${auth.token}`
  return config
})

// Expired or invalid token -> back to the login page.
api.interceptors.response.use(
  (r) => r,
  (error) => {
    if (error.response?.status === 401) {
      useAuth().logout()
      router.push({ name: 'login' })
    }
    return Promise.reject(error)
  },
)

export default api
```

Bearer tokens are sent in a header, not in cookies, so you do **not**
need `withCredentials`, and CSRF attacks do not apply.

## 16.4 Login store (Pinia)

`src/stores/auth.js`:

```js
import { defineStore } from 'pinia'
import api from '../api'

export const useAuth = defineStore('auth', {
  state: () => ({
    token: sessionStorage.getItem('token'),
    user: null,
  }),
  getters: { loggedIn: (s) => !!s.token },
  actions: {
    async login(email, password) {
      const { data } = await api.post('/login', { email, password })
      // data = { token, token_type: "Bearer", expires_in: 900 }
      this.token = data.token
      sessionStorage.setItem('token', data.token)
      await this.fetchMe()
    },
    async fetchMe() {
      const { data } = await api.get('/me')
      this.user = data
    },
    logout() {
      this.token = null
      this.user = null
      sessionStorage.removeItem('token')
    },
  },
})
```

Notes:

- Tokens live `token_ttl_secs` seconds (default 900 = 15 minutes; set in
  `[auth]`). When it ends, the API answers `401` and the interceptor
  sends the user to the login page.
- `sessionStorage` is cleared when the tab closes. It is still readable
  by JavaScript, so keep your frontend free of XSS: never use `v-html`
  with user data.
- `/login` is rate limited. Show the `429` message (it starts with "too many
  requests") if it happens.

## 16.5 Showing validation errors

When validation fails, the API answers `422`:

```json
{ "message": "The email field must be a valid email address.",
  "errors": { "email": ["The email field must be a valid email address."] } }
```

A small helper and a form:

```vue
<script setup>
import { ref } from 'vue'
import api from '../api'

const form = ref({ total: '', note: '' })
const errors = ref({})
const message = ref('')

async function save() {
  errors.value = {}
  message.value = ''
  try {
    await api.post('/orders', form.value)
    message.value = 'Saved'
  } catch (e) {
    if (e.response?.status === 422) errors.value = e.response.data.errors ?? {}
    else message.value = e.response?.data?.message ?? 'Network error'
  }
}
</script>

<template>
  <form @submit.prevent="save">
    <input v-model="form.total" placeholder="Total" />
    <small v-if="errors.total">{{ errors.total[0] }}</small>

    <input v-model="form.note" placeholder="Note" />
    <small v-if="errors.note">{{ errors.note[0] }}</small>

    <button>Save</button>
    <p>{{ message }}</p>
  </form>
</template>
```

Every other error has the same simple shape, `{"message": "..."}`, so
`e.response.data.message` is always safe to show.

| Status | Meaning for the UI |
|---|---|
| 401 | not logged in or token expired: go to login |
| 403 | logged in, but not allowed (policy): show "not allowed" |
| 404 | not found |
| 409 | conflict, e.g. email already taken |
| 422 | show `errors.<field>[0]` under each input |
| 429 | too many requests: wait and retry |
| 500 | show "something went wrong" and the `X-Request-Id` header |

## 16.6 Lists and pagination

`GET /orders?page=2&per_page=20` returns:

```json
{ "data": [ { "id": 21, "total": 9.5, "note": null, "paid": false } ],
  "meta": { "total": 57, "page": 2, "per_page": 20, "last_page": 3 } }
```

```vue
<script setup>
import { ref, watch } from 'vue'
import api from '../api'

const page = ref(1)
const orders = ref([])
const meta = ref({})

async function load() {
  const { data } = await api.get('/orders', { params: { page: page.value, per_page: 20 } })
  orders.value = data.data
  meta.value = data.meta
}
watch(page, load, { immediate: true })
</script>

<template>
  <ul><li v-for="o in orders" :key="o.id">#{{ o.id }} {{ o.total }}</li></ul>
  <button :disabled="page <= 1" @click="page--">Previous</button>
  {{ meta.page }} / {{ meta.last_page }}
  <button :disabled="page >= meta.last_page" @click="page++">Next</button>
</template>
```

## 16.7 Protect pages in the router

```js
// src/router/index.js
router.beforeEach((to) => {
  const auth = useAuth()
  if (to.meta.requiresAuth && !auth.loggedIn) return { name: 'login' }
})
```

Hiding a page is only for comfort. The real protection is on the API:
`auth::required()` and policies (chapter 11) check every request.

## 16.8 Deploying API and frontend together

Two common setups:

1. **Same domain** (simplest, no CORS): a reverse proxy serves the Vue
   build at `https://example.com/` and forwards `https://example.com/api/`
   to fornthulani. See chapter 18.
2. **Two domains**: `https://app.example.com` (static files on any CDN)
   and `https://api.example.com` (fornthulani), with
   `CORS_ALLOWED_ORIGINS=https://app.example.com`.

Next: [Testing](17-testing.md).
