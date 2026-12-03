# 22. Coming from Laravel

If you know Laravel, you already know most of fornthulani. The ideas are
the same (routes, controllers, form requests, Eloquent-style models,
policies, observers, jobs); only the syntax is Rust. The big difference:
mistakes are found by the compiler **before** the app runs.

## 22.1 Commands

| Laravel | fornthulani |
|---|---|
| `laravel new shop` | `fornthulani new shop --db mysql` |
| `php artisan serve` | `cargo run` |
| `php artisan make:controller` | `fornthulani g controller Order` |
| `php artisan make:model -m` | `fornthulani g model Order total:float note:text?` |
| `php artisan make:migration` | `fornthulani g migration add_status_to_orders` |
| `php artisan make:request` | `fornthulani g request Order total:float` |
| `php artisan make:model -mcr --api` | `fornthulani g resource Order total:float note:text? paid:bool` |
| (owner-only resource, by hand) | `fornthulani g resource Order ... --owned` |
| `php artisan make:policy` | `fornthulani g policy Order` |
| `php artisan make:observer` | `fornthulani g observer Order` |
| `php artisan make:job` | `fornthulani g job SendInvoice` |
| `php artisan make:middleware` | `fornthulani g plugin TenantFromHeader` |
| (a package) | `fornthulani g package tenant` |
| `php artisan migrate` | `cargo run -- migrate` |
| `php artisan migrate --seed` | `cargo run -- migrate --seed` |
| `php artisan migrate:fresh --seed` | `cargo run -- migrate:fresh --seed` |
| `php artisan migrate:rollback` | `cargo run -- migrate:rollback` |
| `php artisan migrate:status` | `cargo run -- migrate:status` |
| `php artisan db:seed` | `cargo run -- db:seed` |
| `php artisan queue:work` | `cargo run -- queue:work` |
| `php artisan queue:failed` / `queue:retry` | `cargo run -- queue:failed` / `queue:retry <id\|all>` |
| `php artisan schedule:run` | `cargo run -- schedule:run` |
| `php artisan schedule:list` | `cargo run -- schedule:list` |
| `php artisan route:list` | read `src/routes/` (one file per resource) |
| `composer require` | `cargo add` |

## 22.2 Files

| Laravel | fornthulani |
|---|---|
| `routes/api.php` | `src/routes/*.rs` |
| `app/Http/Controllers` | `src/controllers/` |
| `app/Http/Requests` | `src/requests/` |
| `app/Models` | `src/models/` |
| `app/Policies` | `src/policies/` |
| `app/Observers` | `src/observers/` |
| `app/Jobs` | `src/jobs/` |
| `app/Http/Middleware` | `src/plugins/` |
| `app/Services` (common practice) | `src/services/` |
| `database/migrations` | `src/migrations/` |
| `database/seeders` | `src/seeders.rs` |
| `config/*.php` + `.env` | `fornthulani.toml` + `.env` |
| `storage/logs/laravel.log` | `storage/logs/app.log` |

## 22.3 Code side by side

### Routes

```php
Route::get('/orders', [OrderController::class, 'index']);
Route::post('/orders', [OrderController::class, 'store'])->middleware('auth:sanctum');
Route::prefix('v1')->group(fn () => ...);
```

```rust
router.get("/orders", order::index);
router.post("/orders", order::store).with(auth::required());
router.group("/v1", |r| { /* ... */ });
```

### Validation

```php
$data = $request->validate(['total' => 'required|numeric', 'note' => 'nullable|string']);
```

```rust
// rules in src/requests/order.rs: .field("total", "required|numeric")
let input: StoreOrder = req.validated()?;     // 422 with errors.<field>
```

The rule strings are the same as Laravel's (`required|email|max:255`,
`unique:users,email`, ...).

### Eloquent vs the ORM

| Eloquent | fornthulani |
|---|---|
| `Order::all()` | `Order::all()?` |
| `Order::find($id)` | `Order::find(id)?` (an `Option`) |
| `Order::findOrFail($id)` | `Order::find_or_fail(id)?` (404) |
| `Order::where('paid', true)->get()` | `Order::query().where_eq("paid", true).get()?` |
| `->where('total', '>', 10)` | `.where_("total", ">", 10)` |
| `->orderByDesc('id')` | `.order_by_desc("id")` |
| `->paginate(20)` | `.paginate(page, 20)?` |
| `Order::create($data)` | `Order::create(&data)?` (only `FILLABLE` columns) |
| `$order->update($data)` | `order.update(&data)?` |
| `$order->delete()` | `order.delete()?` |
| `Post::with('comments')` | `Post::with(&["comments"])` |
| `$fillable`, `$hidden`, `$casts` | `FILLABLE`, `HIDDEN`, `CASTS` |
| `SoftDeletes` | soft deletes + `with_trashed()`, `restore()` |
| `DB::transaction(fn () => ...)` | `Db::transaction(\|tx\| ...)` |

### Policies

```php
$this->authorize('update', $order);
```

```rust
policies::authorize(req, Ability::Update, &order)?;    // 401 / 403
```

Like Laravel, a policy method you did not write **denies**, and so does a
model without any policy. Resources made with `--owned` call `authorize`
for you in the generated controller.

### Observers

```php
class OrderObserver { public function created(Order $order) { ... } }
Order::observe(OrderObserver::class);
```

```rust
impl ModelObserver<Order> for OrderObserver {
    fn created(&self, order: &Order, ex: &dyn Executor) -> OrmResult<()> { /* ... */ Ok(()) }
}
Order::observe(OrderObserver);
```

Returning `Err(OrmError::Rejected("..".into()))` from `creating`,
`updating` or `deleting` stops the change and answers `422` with your
message.

### Jobs

```php
SendInvoice::dispatch($order->id)->onQueue('mail')->delay(now()->addMinutes(5));
```

```rust
SendInvoice { order_id }.pending().on_queue("mail").delay(300).dispatch()?;
```

Chains, batches, unique jobs, retries with backoff and timeouts work as
in Laravel (chapter 14). `dispatch_on(tx)` saves the job in the same
transaction as your data, so a job never runs for data that was rolled
back.

### Scheduler

```php
$schedule->job(new SendDigest)->weekdays()->at('08:00');
```

```rust
Schedule::new().job("digest", "0 8 * * 1-5", || SendDigest {})
```

## 22.4 What is different (and why)

| Topic | Laravel | fornthulani |
|---|---|---|
| Views | Blade | none: JSON API only, use Vue/React/mobile (chapter 16) |
| Speed | PHP per request | compiled binary, no boot per request |
| Errors | found at run time | most found by the compiler |
| Deploy | PHP, extensions, Composer | one binary (chapter 18) |
| Secrets | `APP_KEY` can be weak | the app refuses to start with a short `JWT_SECRET` |
| Mass assignment | `$fillable` or `$guarded` | `FILLABLE` only (an allow-list) |
| Error details | `APP_DEBUG=true` can leak them | never sent to the client, only logged |
| Facades / magic | many | none: every function is a normal import you can jump to |

Back to the [table of contents](README.md).
