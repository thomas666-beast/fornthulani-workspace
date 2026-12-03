# 2. Your first API in 10 minutes

We will build a small blog API:

- users log in and get a token,
- anyone can read posts,
- signed-in users can write posts,
- only the author of a post can edit or delete it,
- a welcome email job runs in the background when a user is created.

Every step shows the command and what you should see.

## Step 1: create the project

```sh
$ fornthulani new blog --db sqlite
created blog (API + sqlite + auth + logging)
$ cd blog
```

`--db` can be `sqlite`, `postgres` or `mysql` (`mariadb` works too). You
get a complete, compiling project: config, a `users` table, JWT login,
logging, CORS, policies, observers, jobs, and freshly generated secrets in
`.env`.

Using PostgreSQL or MySQL? Open `.env` and set the URL of the database you
created in chapter 1:

```sh
DATABASE_URL=postgres://shop:change-me@127.0.0.1:5432/shop
# or
DATABASE_URL=mysql://shop:change-me@127.0.0.1:3306/shop
```

## Step 2: create the database tables and run

```sh
$ cargo run -- migrate --seed
Migrated: 00000000000001_create_jobs_tables
Migrated: 00000000000002_add_job_chains
Migrated: 20260101000001_create_users_table
Seeded: DemoUserSeeder

$ cargo run
listening on http://127.0.0.1:8080 (development)
```

`--seed` created a demo user (development only):
`demo@example.com` / `hunter2hunter2`.

Leave the server running and open a **second terminal** in the same folder:

```sh
$ ./curl.sh
...
Passed: 10  Failed: 0
```

`curl.sh` is a smoke test that comes with every project.

## Step 3: log in

```sh
$ curl -s -X POST localhost:8080/login \
    -H 'content-type: application/json' \
    -d '{"email":"demo@example.com","password":"hunter2hunter2"}'
{"expires_in":900,"token":"eyJhbGciOi...","token_type":"Bearer"}
```

Save the token in a variable so the next commands are short (`jq` is a
small JSON tool: `sudo apt install jq` or `brew install jq`):

```sh
$ TOKEN=$(curl -s -X POST localhost:8080/login -H 'content-type: application/json' \
    -d '{"email":"demo@example.com","password":"hunter2hunter2"}' | jq -r .token)
$ curl -s localhost:8080/me -H "Authorization: Bearer $TOKEN"
{"created_at":"2026-01-01T10:00:00Z","email":"demo@example.com","id":1,"updated_at":"..."}
```

The password hash is never in the output: the `User` model lists it in
`HIDDEN`.

## Step 4: add posts

Stop the server (Ctrl+C) and generate a full resource:

```sh
$ fornthulani g resource Post title:string body:text? published:bool --owned
added resource Post -> /posts
  policy src/policies/post_policy.rs
  migration 20260115093000_create_posts_table
  cargo run -- migrate && cargo run
```

That one command wrote:

| File | What it is |
|---|---|
| `src/models/post.rs` | the `Post` model (`FILLABLE` = title, body, published) |
| `src/migrations/m..._create_posts_table.rs` | the table, with `user_id` linked to `users` |
| `src/requests/post.rs` | validation for create (`StorePost`) and update (`UpdatePost`) |
| `src/controllers/post.rs` | `index`, `show`, `store`, `update`, `destroy` |
| `src/routes/post.rs` | the 6 routes; writes need a token |
| `src/policies/post_policy.rs` | who may do what (`--owned`: only the author edits/deletes) |

Field types: `string`, `text`, `email`, `integer`, `bigint`, `float`, `decimal`,
`bool`, `date`, `datetime`, `json`, `uuid` and `foreign` (for `<name>_id`
columns linked to `<plural name>.id`). See
[docs/24-model-types.md](24-model-types.md) for what each one becomes.
Add `?` to make a field optional (nullable), like `body:text?`.

Run the new migration and start again:

```sh
$ cargo run -- migrate
Migrated: 20260115093000_create_posts_table
$ cargo run
```

## Step 5: use the posts API

In the second terminal:

```sh
# create (needs the token)
$ curl -s -X POST localhost:8080/posts -H "Authorization: Bearer $TOKEN" \
    -H 'content-type: application/json' -d '{"title":"Hello world"}'
{"body":null,"created_at":"...","id":1,"published":false,"title":"Hello world","updated_at":"...","user_id":1}

# list (public), with paging and sorting
$ curl -s 'localhost:8080/posts?page=1&per_page=10&sort=-created_at'
{"data":[{...}],"meta":{"last_page":1,"page":1,"per_page":10,"total":1}}

# show one
$ curl -s localhost:8080/posts/1

# update only some fields
$ curl -s -X PATCH localhost:8080/posts/1 -H "Authorization: Bearer $TOKEN" \
    -H 'content-type: application/json' -d '{"published":true}'

# delete
$ curl -s -X DELETE localhost:8080/posts/1 -H "Authorization: Bearer $TOKEN" -i | head -1
HTTP/1.1 204 No Content
```

Now try what an attacker would try:

```sh
# no token
$ curl -s -X POST localhost:8080/posts -H 'content-type: application/json' -d '{"title":"x"}'
{"message":"missing bearer token"}                       # 401

# invalid data
$ curl -s -X POST localhost:8080/posts -H "Authorization: Bearer $TOKEN" \
    -H 'content-type: application/json' -d '{"title":""}'
{"errors":{"title":["The title field is required."]},"message":"The title field is required."}   # 422

# try to create a post "as" another user
$ curl -s -X POST localhost:8080/posts -H "Authorization: Bearer $TOKEN" \
    -H 'content-type: application/json' -d '{"title":"x","user_id":999}'
{..., "user_id":1}                                       # the owner always comes from the token
```

And if you edit a post that belongs to someone else you get
`403 {"message":"forbidden: This action is unauthorized."}`.

## Step 6: see the background job

When the demo user was created, `UserObserver::created`
(`src/observers/user_observer.rs`) queued a `SendWelcomeEmail` job.
Run the worker once:

```sh
$ cargo run -- queue:status
queue      pending  running  succeeded   failed  done/hour
mail             1        0          0        0          0
$ cargo run -- queue:work --once
[...] INFO  welcome email to user 1 (job 1, attempt 1)
processed 1 (succeeded 1, retried 0, failed 0)
```

In real life you run `cargo run -- queue:work` (without `--once`) as a
second, long-running process next to the API.

## Step 7: what to change first

1. `src/policies/post_policy.rs`: your authorization rules.
2. `src/requests/post.rs`: tighten validation, e.g. `max:120` on the title.
3. `src/models/post.rs`: add relations (`author`, `comments`).
4. `fornthulani.toml`: set `[cors] allowed_origins` if a browser app will call the API.
5. `src/jobs/send_welcome_email.rs`: plug in your real mailer.

You now have the full loop: **generate, migrate, run, call**. The next
chapters explain each part in detail. If you prefer to learn with a
bigger, complete project first, follow the
[taskboard tutorial](23-tutorial-taskboard.md).

Next: [Project structure](03-project-structure.md).
