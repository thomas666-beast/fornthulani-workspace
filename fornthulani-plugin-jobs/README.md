# fornthulani-plugin-jobs

Background jobs for [fornthulani](../fornthulani), stored in the database
you already have (through `fornthulani-plugin-orm`): **SQLite, PostgreSQL or
MySQL/MariaDB, same schema**. Retries with backoff, delays, priorities, named
queues, unique jobs, batches, chains, a scheduler, and `queue:*` commands.
No Redis or broker to run.

```rust
// 1. define a job: a serialisable struct with a run method
#[derive(Serialize, Deserialize)]
struct SendWelcome { user_id: i64 }

impl Job for SendWelcome {
    const NAME: &'static str = "send_welcome";   // stored with every queued job
    const QUEUE: &'static str = "mail";
    const MAX_ATTEMPTS: u32 = 5;
    fn run(&self, ctx: &JobContext<'_>) -> Result<(), JobError> {
        let user = User::find_or_fail(self.user_id)?;   // an ORM error => retry
        mailer::send(&user).map_err(JobError::retry)?;  // transient: try again later
        if user.banned { return Err(JobError::permanent("banned")); }  // give up
        Ok(())
    }
}

// 2. register (in the worker process) and add the tables to your migrations
jobs::register::<SendWelcome>();
all.extend(fornthulani_plugin_jobs::migrations());

// 3. dispatch from anywhere (a controller, another job, a script)
SendWelcome { user_id: 7 }.dispatch()?;                                    // now
SendWelcome { user_id: 7 }.pending().delay(300).dispatch()?;               // in 5 min
SendWelcome { user_id: 7 }.pending().at(1_900_000_000).dispatch()?;        // at a time
SendWelcome { user_id: 7 }.pending().on_queue("vip").priority(1).dispatch()?;

// 4. run the worker (a second process, same binary + database)
//    cargo run -- queue:work
```

## With the generator

Every app made with `fornthulani new <app> --db sqlite|postgres|mysql` has
jobs wired in: the dependency, the tables in `src/migrations`, `[jobs]` in
`fornthulani.toml`, `src/jobs/mod.rs` (registration and the schedule), an
example `SendWelcomeEmail` job queued by `UserObserver`, and the `queue:*` /
`schedule:*` commands in `main.rs`.

```sh
fornthulani g job SendInvoice     # src/jobs/send_invoice.rs, registered in src/jobs/mod.rs
cargo run -- queue:work           # the worker: a second process, same binary
```

By hand: add the dependency (feature `sqlite`, `postgres` or `mysql`,
matching your ORM driver) and wire the steps above.

## Dispatching

| | |
|---|---|
| `job.dispatch()?` | queue now, returns the job id |
| `.pending().delay(secs)` / `.at(unix)` | not before |
| `.on_queue("x")`, `.priority(n)` | lower priority number runs first |
| `.max_attempts(n)`, `.timeout(secs)` | per-dispatch overrides |
| `.unique(key)`, `.unique_for(secs)`, `.unique_replace()`, `.unique_per_queue()` | see below |
| `job.dispatch_on(tx)?` | queue inside a transaction (below) |
| `Batch::new().add_job(a).add_job(b).dispatch()?` | many jobs, one call, returns a batch id |
| `Chain::new().then(a).then(b).dispatch()?` | one after another, returns the first job's id |

**Inside a transaction.** `Db::transaction(|tx| { order.save_on(tx)?; SendReceipt{..}.dispatch_on(tx) })`:
the job row is written in the same transaction, so workers see it only
after commit, and it never exists if the transaction rolls back.

**Unique jobs.** With a key (`fn unique_key(&self)` or `.unique("k")`), a
second dispatch while one is pending returns the *existing* id
(`unique_replace()` overwrites its payload instead). The key is released
when the job succeeds or fails for good. `unique_for(60)` = "one per 60 s":
the key expires after 60 s even if the job is still pending. Keys are
global by default, `unique_per_queue()` scopes them to the queue. Unique
keys are ignored inside batches.

**Batches.** `Batch::find(id)?` gives `total`, `pending`, `succeeded`,
`failed`, `finished_at` and `status()`: `Running`, `Succeeded`, or
`Failed` — *failed if any job fails for good, unless `allow_failures(true)`*.

**Chains.** Each job starts only after the previous one succeeded:

```rust
Chain::new()
    .then(ChargeCard { order_id })
    .then(SendReceipt { order_id })
    .then_pending(AskForReview { order_id }.pending().delay(86_400)) // a day later
    .dispatch()?;                                                    // or .dispatch_on(tx)
```

If a job fails for good, the rest never run; `queue:retry <id>` on the
failed job continues the chain. The remaining links travel as JSON on the
current job's row (at most 100 jobs). Unique keys and batches do not apply
to chained jobs.

## Defining jobs

Constants on `Job`: `NAME` (required — never rename while jobs are
queued), `QUEUE` (default: `default_queue`), `MAX_ATTEMPTS` (3),
`TIMEOUT_SECS` (60), `PRIORITY` (0), `TRANSACTION` (run inside a DB
transaction: commit on `Ok`, rollback on any error or panic; use
`ctx.db()` for the writes), `UNIQUE_FOR_SECS`, `UNIQUE_MODE`, `UNIQUE_SCOPE`.

Methods: `run`, `backoff()`, `unique_key()`, and hooks `before_run`,
`after_run`, `on_failure` (final failure), `on_retry(attempt)`.

`JobContext`: `job_id`, `attempt` (1-based), `max_attempts`, `queue`,
`db()` (the open transaction for `TRANSACTION` jobs, else the shared
connection), `is_cancelled()`, `config()`, and `app_config::<T>()` for
values you registered with `jobs::set_app_config(MyConfig {..})`.

Global listeners: `jobs::on_success`, `on_failure`, `before_dispatch`,
`after_dispatch` (each gets a `JobEvent`). A panicking hook or listener is
contained.

## Retries and failure

* `JobError::Retryable` (and any `?` on an ORM error) → rescheduled per the
  job's `backoff()` until `MAX_ATTEMPTS`, then failed.
* `JobError::Permanent` → failed immediately.
* A **panic** is a failure (retryable), with the message and a backtrace
  stored; the worker keeps running.
* A failed job keeps its `error`, `attempts`, `failed_at`, `duration_ms`
  (and `trace` for panics). `queue:retry <id>` requeues it: by default it
  keeps its attempts and gets exactly one more try; `--reset-attempts`
  starts over.

Backoff: `Backoff::schedule(&[30,120,600])` (the default: 30 s, 120 s, then
600 s), `Backoff::exponential(10)`, `Backoff::linear(60)`,
`Backoff::custom(|attempt| ..)`, plus `.max(secs)` and `.jitter(true)` (±20%).

**Timeouts.** Each run is on its own thread and the worker stops waiting
after `TIMEOUT_SECS`: the job is failed/rescheduled and
`ctx.is_cancelled()` turns true. **Rust cannot kill a thread**, so a job
that ignores the flag keeps running in the background. Check the flag in
long loops.

## The worker

```
cargo run -- queue:work                           every queue, forever
cargo run -- queue:work --once                    one batch (batch_size jobs), then exit
cargo run -- queue:work --queues high,default     only these: high first, default when high is idle
cargo run -- queue:work --queues 'critical,*'     critical first, then every other queue
cargo run -- queue:work --concurrency 8
```
Without `--queues` the worker serves **every queue** (paused queues are
skipped), so a job on a queue you forgot to list is never stuck.
Polls every `poll_interval_ms`. A job whose worker died is recovered after
its reservation (`timeout + 30 s`) expires. Jobs of a type this process did
not `register` are retried later (so a worker that is behind a deploy does
not lose them) and fail after `MAX_ATTEMPTS`.

## Commands

```
queue:work [--once] [--queues a,b] [--concurrency N]
queue:status                   pending / running / succeeded / failed per queue (+ done last hour)
queue:monitor                  the same, live
queue:failed [--limit N]       failed jobs with their errors
queue:retry <id|all> [--reset-attempts]
queue:forget <id>              delete one job
queue:flush                    purge finished jobs older than the [jobs] ages
queue:clear [queue]            delete pending jobs
queue:pause <queue> / queue:resume <queue>
schedule:run / schedule:list
```
Wire them into `main` with
`fornthulani_plugin_jobs::cli::handle(&args, Some(&schedule))`; it returns
`None` for commands that are not its own.

## Scheduling

```rust
pub fn schedule() -> Schedule {
    Schedule::new()
        .job("cleanup", "every 10 minutes", || Cleanup::default())
        .job("report", "0 8 * * 1-5", || DailyReport::default()).only_in(&["production"])
}
```
Call `schedule:run` **every minute** from cron or a systemd timer. Cron
(`*`, `*/n`, `a,b`, `a-b`, `a-b/n`) and `every N minutes|hours|days`,
`hourly`, `daily`; all UTC; nothing finer than a minute. Each firing carries the unique
key `schedule:<name>:<minute>`, so it is safe to run `schedule:run` on
several machines. Disable with `[jobs] schedule_enabled = false` /
`schedule_disabled = ["name"]` (env `JOBS_SCHEDULE_ENABLED`,
`JOBS_SCHEDULE_DISABLED=a,b`); `only_in(&["production"])` compares with
`APP_ENV`; override one task with `JOBS_SCHEDULE_<NAME>="every 5 minutes"`.

## Configuration (`[jobs]` in `fornthulani.toml`)

Every key has a `JOBS_<KEY>` environment override.

| key | default | |
|---|---|---|
| `default_queue` | `default` | |
| `poll_interval_ms` | 100 | sleep when idle |
| `batch_size` | 10 | jobs per `queue:work --once` |
| `max_concurrency` | 4 | worker threads |
| `default_timeout_secs` | 60 | |
| `default_max_attempts` | 3 | |
| `purge_succeeded_after_secs` | 86400 | `queue:flush` |
| `purge_failed_after_secs` | 604800 | `queue:flush` |
| `slow_job_threshold_ms` | 5000 | slower jobs are logged |
| `schedule_enabled` / `schedule_disabled` | true / [] | |

Call `jobs::configure(cfg.jobs.clone())` at startup.

## Monitoring

* Logs on stderr: `[jobs] slow job #12 send_welcome (mail) took 7312ms`,
  `[jobs] job #12 ... failed (attempt 2/5): <error>; retrying in 120s`,
  `... FAILED for good ...`.
* `queue:status`, `queue:monitor`, `queue:failed`.
* **SQL log:** wrap the connection in `LoggedConnection` (generated apps:
  `QUERY_LOG=1`); every statement and its duration is printed, never the
  bound values.
* The tables are plain SQL (`jobs`, `job_batches`, `job_queues`): query
  them from your own dashboards.

## Scaling

* More throughput: raise `max_concurrency`, or run several worker
  processes (they are independent and safe together).
* Separate queues: `--queues mail` workers for slow work, a `--queues
  default` worker that never waits behind it; give each its own concurrency.
* The database is the bottleneck: claims are one `SELECT` + one
  compare-and-set `UPDATE` per job. Expect hundreds of jobs per second on
  PostgreSQL and MySQL/MariaDB, fewer on SQLite (a single writer). Keep `queue:flush` running.

## Delivery guarantees and trade-offs — read this

* **At least once.** A worker that dies mid-job leaves it `running`; after
  the reservation expires it is retried — so a job can run twice. **Write
  idempotent jobs.**
* **Dispatch happens before the response.** Calling `dispatch()` in a
  controller saves the job immediately. If the HTTP response then fails
  (timeout, dropped connection, a later error), the job still runs. Use
  `dispatch_on(tx)` inside the transaction that holds the rest of the
  work, and/or a unique key, when that matters.
* Timeouts abandon a job, they do not kill it (see above).
* Timestamps are UTC ISO-8601 text; times compare as strings.
* `queue:work` processes are not coordinated with each other beyond the
  database claim (no leader, no rate limiting beyond priority).

## When not to use this

High volume (thousands of jobs per second), cross-service fan-out,
delivery guarantees stronger than at-least-once, or jobs written in other
languages: use a real broker — Redis (e.g. `apalis`), RabbitMQ or SQS.
A database queue is for "send this email, resize this image, call this
API" in an app that already has a database.

## Not in v1

No Redis/RabbitMQ/SQS backends, no cron beyond the simple forms above, no
distributed coordination, no job middleware, no per-type rate limiting, no
separate dead-letter table (failed jobs stay in `jobs` with
`status = 'failed'`), no conditional dispatch.

Notes:

* The default backoff is the 30 / 120 / 600 s schedule; `Backoff::exponential`
  is one call away.
* Stack traces are stored for panics only (a returned `JobError` has no trace).
* Timeouts cancel cooperatively (see above); they do not kill a thread.
* Unique keys are ignored inside batches and chains.
