# 30. Reference: jobs, queues and scheduling

The jobs plugin (`fornthulani-plugin-jobs`). Jobs are stored in your own
database (tables `jobs` and `job_batches`, created by the first
migration), so there is no Redis or broker to run. Guided introduction:
[jobs and queues](14-jobs-queues.md).

```rust
use fornthulani_plugin_jobs::{self as jobs, Backoff, Batch, Chain, Job, JobContext, JobError, Schedule};
```

## Writing a job

```bash
fornthulani g job SendInvoice      # src/jobs/send_invoice.rs + registration in src/jobs/mod.rs
```

```rust
#[derive(Debug, Serialize, Deserialize)]
pub struct SendInvoice {
    pub order_id: i64,            // keep payloads small: ids, never whole models or secrets
}

impl Job for SendInvoice {
    const NAME: &'static str = "send_invoice";   // stored in the table: never rename while queued
    const QUEUE: &'static str = "mail";
    const MAX_ATTEMPTS: u32 = 5;

    fn run(&self, ctx: &JobContext<'_>) -> Result<(), JobError> {
        let order = Order::find_or_fail(self.order_id)?;          // database error -> retried
        mailer::send(&order).map_err(JobError::retry)?;           // temporary -> retried
        if order.email.is_empty() {
            return Err(JobError::permanent("order has no email"));  // give up now
        }
        Ok(())
    }
}
```

Every job type must be registered at startup, in `src/jobs/mod.rs`
(`g job` does it):

```rust
pub fn boot(cfg: &crate::config::Config) {
    jobs::configure(cfg.jobs.clone());
    jobs::register::<send_invoice::SendInvoice>();
}
```

A worker that receives an unregistered name fails the job with "no
handler registered".

## Dispatching

```rust
SendInvoice { order_id: 7 }.dispatch()?;                     // returns the job id

SendInvoice { order_id: 7 }
    .pending()
    .on_queue("priority-mail")
    .delay(600)                // seconds from now (or .at(unix_secs))
    .priority(-10)             // lower runs first
    .max_attempts(10)
    .timeout(120)
    .unique("invoice:7")       // at most one pending job with this key
    .dispatch()?;

// inside a database transaction: the job exists only if the transaction commits
Db::transaction(|tx| {
    let order = Order::create_on(tx, &input)?;
    SendInvoice { order_id: order.id.unwrap() }.dispatch_on(tx)?;
    Ok(())
})?;
```

Use `dispatch_on(tx)` whenever the job depends on data written in the
same transaction; otherwise a worker could pick the job before the data
exists, or run it for data that was rolled back.

### `PendingDispatch` methods

| Method | Meaning |
|---|---|
| `.on_queue(name)` | override `QUEUE` |
| `.delay(secs)`, `.at(unix_secs)` | run later |
| `.priority(p)` | override `PRIORITY` (lower first) |
| `.max_attempts(n)`, `.timeout(secs)` | override the constants |
| `.unique(key)` | unique key for this dispatch |
| `.unique_for(secs)` | hold the key for N seconds (0 = until the job finishes) |
| `.unique_replace()` | a new dispatch replaces the pending job's payload and time |
| `.unique_per_queue()` | the key is unique per queue instead of globally |
| `.dispatch()`, `.dispatch_on(executor)` | queue it; returns the id |

## The `Job` trait

| Constant | Default | Meaning |
|---|---|---|
| `NAME` | required | stable name stored with the job |
| `QUEUE` | `""` = `default_queue` | queue name |
| `MAX_ATTEMPTS` | `0` = `default_max_attempts` (3) | total runs including the first |
| `TIMEOUT_SECS` | `0` = `default_timeout_secs` (60) | after this, the run is abandoned |
| `PRIORITY` | `0` | lower runs first |
| `TRANSACTION` | `false` | run inside a transaction; use `ctx.db()` for writes; rolled back on error or panic |
| `UNIQUE_FOR_SECS` | `0` | how long the unique key is held (0 = until finished) |
| `UNIQUE_MODE` | `UniqueMode::Ignore` | `Ignore` keeps the existing job (the new dispatch returns its id); `Replace` overwrites it |
| `UNIQUE_SCOPE` | `UniqueScope::Global` | or `PerQueue` |

| Method | Default | Meaning |
|---|---|---|
| `run(&self, ctx)` | required | the work |
| `backoff()` | 30 s, 120 s, 600 s | delays between attempts |
| `unique_key(&self)` | `None` | e.g. `Some(format!("invoice:{}", self.order_id))` |
| `before_run`, `after_run` | nothing | hooks around every run |
| `on_retry(attempt, ctx)` | nothing | a failed run will be retried |
| `on_failure(err, ctx)` | nothing | the job failed for good (alert, compensate) |

### `JobError`

| Value | Effect |
|---|---|
| `JobError::retry(msg)` | retried after the backoff delay until `MAX_ATTEMPTS` |
| `JobError::permanent(msg)` | failed now, no more attempts |
| `?` on an `OrmError` | `retry` (database errors are usually temporary) |
| a panic | treated as a failed attempt; the panic location is stored |

### `JobContext`

| Item | Meaning |
|---|---|
| `ctx.job_id`, `ctx.attempt` (1 on the first run), `ctx.max_attempts`, `ctx.queue` | |
| `ctx.db()` | the transaction (with `TRANSACTION = true`) or the shared connection |
| `ctx.is_cancelled()` | `true` after the timeout: long jobs should check it and return |
| `ctx.config()` | the `JobsConfig` |
| `ctx.app_config::<T>()` | a value stored with `jobs::set_app_config(value)` |

Rust cannot kill a thread. On timeout the worker abandons the run (marks
it for retry or failure) and sets `is_cancelled()`; the thread finishes
on its own. Make jobs idempotent: a job may run more than once (after a
timeout or a crash), so check state first ("already sent?").

## Backoff

```rust
fn backoff() -> Backoff {
    Backoff::exponential(10).max(3600).jitter(true)   // 10 s, 20 s, 40 s ... at most 1 h, +-20 %
}
```

| Constructor | Delays |
|---|---|
| `Backoff::schedule(&[30, 120, 600])` | the default; the last value repeats |
| `Backoff::exponential(base)` | `base * 2^(attempt-1)` |
| `Backoff::linear(step)` | `step * attempt` |
| `Backoff::custom(fn(u32) -> u64)` | your function |
| `.max(secs)`, `.jitter(true)` | cap, random +-20 % (spreads retries after an outage) |

## Batches and chains

```rust
// many jobs, followed as one group
let batch_id = Batch::new()
    .named("import-2026-11")
    .allow_failures(true)                  // otherwise one failure marks the batch failed
    .add_job(ImportRow { row: 1 })
    .add_pending(ImportRow { row: 2 }.pending().on_queue("import"))
    .dispatch()?;

let info = Batch::find(batch_id)?;         // Option<BatchInfo>
// BatchInfo { id, name, total, pending, failed, succeeded, allow_failures, created_at, finished_at }

// jobs one after another: each starts only after the previous one succeeded
Chain::new()
    .then(ChargeCard { order_id })
    .then(SendReceipt { order_id })
    .then_pending(AskForReview { order_id }.pending().delay(86_400))
    .dispatch()?;
```

If a chained job fails for good, the rest does not run; `queue:retry <id>`
continues the chain. A chain holds at most 100 jobs. Unique keys are
ignored inside batches and chains.

## Global listeners

```rust
jobs::on_failure(|e| fornthulani_plugin_log::error!("job {} {} failed: {:?}", e.name, e.job_id, e.error));
jobs::on_success(|e| metrics::observe(&e.name, e.duration_ms));
jobs::before_dispatch(|e| { /* ... */ });
jobs::after_dispatch(|e| { /* ... */ });
```

`JobEvent` fields: `job_id`, `name`, `queue`, `attempt`, `duration_ms`,
`error`.

## The worker

Run the same binary a second time:

```bash
cargo run -- queue:work                          # all queues, [jobs] max_concurrency threads
cargo run -- queue:work --queues mail,default    # only these queues, in this order
cargo run -- queue:work --concurrency 8
cargo run -- queue:work --once                   # process what is ready, then exit (cron, tests)
```

Stop it with Ctrl-C or `SIGTERM` (systemd, Docker). A job that was
running at that moment is not lost: jobs left `running` by a stopped or
crashed worker are picked up again by the next worker when their
reservation expires (timeout + 30 s), which is one more reason to make
jobs idempotent. For a clean stop inside your own code, use
`stop_handle()` (below): the worker then finishes the running jobs first. You can run as many workers as you
like, on several machines: each job is claimed by exactly one.

In code: `Worker::new().queues(["mail"]).concurrency(4).once(false).run()?`
returns `WorkerStats`; `worker.stop_handle()` gives an
`Arc<AtomicBool>` to stop it.

## Scheduling

```rust
// src/jobs/mod.rs
pub fn schedule() -> Schedule {
    Schedule::new()
        .job("overdue-reminders", "0 8 * * *", || RemindOverdueTasks {})     // 08:00 UTC daily
        .job("cleanup", "every 10 minutes", || CleanupJob {})
        .job("report", "0 8 * * 1-5", || DailyReport {}).only_in(&["production"])
}
```

Then call `schedule:run` every minute, from cron:

```cron
* * * * * cd /srv/app && ./app schedule:run >> storage/logs/schedule.log 2>&1
```

or a systemd timer. Each due task is dispatched as a normal job, so a
worker must be running.

| Expression (UTC) | Meaning |
|---|---|
| `0 3 * * *` | cron: minute hour day-of-month month day-of-week (`*`, `*/n`, `a`, `a,b`, `a-b`, `a-b/n`; 0 = Sunday) |
| `every minute`, `every hour`, `every day` | |
| `every 5 minutes`, `every 6 hours`, `every 2 days` | |
| `hourly`, `daily` | minute 0, 00:00 |

Intervals shorter than a minute are refused. A wrong expression makes
`schedule:run` fail with the message "schedule task `name`: ..." instead of being
silently ignored; call `jobs::schedule().validate()` in a test to catch
it before deploying.
Running `schedule:run` on several machines is safe: each task carries the
unique key `schedule:<name>:<minute>`, so it fires once per minute.

Operations without a deploy:

- `JOBS_SCHEDULE_ENABLED=false` turns the scheduler off.
- `JOBS_SCHEDULE_DISABLED=cleanup,report` skips tasks.
- `JOBS_SCHEDULE_OVERDUE_REMINDERS="0 9 * * *"` changes one task (the name
  upper-cased, other characters become `_`).

## Commands

| Command | Meaning |
|---|---|
| `queue:work [--once] [--queues a,b] [--concurrency N]` | run the worker |
| `queue:status` | table: queue, pending, running, succeeded, failed, done/hour |
| `queue:monitor` | live status every 2 s |
| `queue:failed [--limit N]` | failed jobs with their errors |
| `queue:retry <id\|all> [--reset-attempts]` | run failed jobs again |
| `queue:forget <id>` | delete one job |
| `queue:flush` | purge old finished jobs (ages from `[jobs]`) |
| `queue:clear [queue]` | delete every pending job (of one queue) |
| `queue:pause <queue>`, `queue:resume <queue>` | stop or restart taking jobs from a queue |
| `schedule:run` | dispatch the tasks due this minute |
| `schedule:list` | the tasks and their expressions |

## `[jobs]` configuration

Every key can be overridden with `JOBS_<KEY>` (for example
`JOBS_MAX_CONCURRENCY=8`).

| Key | Default | Meaning |
|---|---|---|
| `default_queue` | `"default"` | queue of jobs that name none |
| `poll_interval_ms` | `500` in the generated toml (`100` in code) | sleep when nothing is ready |
| `batch_size` | `10` | jobs handled by `queue:work --once` |
| `max_concurrency` | `4` | worker threads |
| `default_timeout_secs` | `60` | |
| `default_max_attempts` | `3` | |
| `purge_succeeded_after_secs` | `86400` (1 day) | for `queue:flush` |
| `purge_failed_after_secs` | `604800` (7 days) | for `queue:flush` |
| `slow_job_threshold_ms` | `5000` | slower jobs are logged as warnings |
| `schedule_enabled` | `true` | |
| `schedule_disabled` | `[]` | task names to skip |

Next: [Reference: policies and observers](31-reference-policies-observers.md)
