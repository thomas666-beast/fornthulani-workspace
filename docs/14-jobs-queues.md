# 14. Jobs, queues and scheduling

A job is work that should not make the client wait: sending an email,
resizing an image, calling a slow API, building a report. The controller
**dispatches** the job (a row in the `jobs` table) and answers right away;
a **worker** process picks it up and runs it.

fornthulani stores jobs in your normal database (SQLite, PostgreSQL or
MySQL/MariaDB). There is no Redis or message broker to install.

```
 API process                        database              worker process
 ─────────────                      ────────              ──────────────
 SendInvoice{..}.dispatch()  ──>  jobs (pending)  ──>  queue:work runs run()
 answer 202 right away                                  retry on error, log, done
```

## 14.1 Your first job

```sh
$ fornthulani g job SendInvoice
added job SendInvoice (src/jobs/send_invoice.rs)
```

```rust
// src/jobs/send_invoice.rs
use fornthulani_plugin_jobs::{Job, JobContext, JobError};
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct SendInvoice {
    pub order_id: i64,
}

impl Job for SendInvoice {
    /// Stored with every queued job: never rename it while jobs are queued.
    const NAME: &'static str = "send_invoice";

    fn run(&self, ctx: &JobContext<'_>) -> Result<(), JobError> {
        let order = Order::find_or_fail(self.order_id)?;       // DB error -> retried
        mailer::send_invoice(&order).map_err(JobError::retry)?; // temporary -> retried
        if order.cancelled {
            return Err(JobError::permanent("order was cancelled")); // give up now
        }
        fornthulani_plugin_log::info!("invoice sent (job {}, attempt {})", ctx.job_id, ctx.attempt);
        Ok(())
    }
}
```

The generator also registers it in `src/jobs/mod.rs`:

```rust
pub fn boot(cfg: &crate::config::Config) {
    jobs::configure(cfg.jobs.clone());
    jobs::register::<send_welcome_email::SendWelcomeEmail>();
    jobs::register::<send_invoice::SendInvoice>();
    // fornthulani:job-register
}
```

Keep the payload small: ids, not whole models. **Never put passwords,
tokens or card numbers in a job**: the payload is stored as plain JSON.

## 14.2 Dispatching

```rust
use fornthulani_plugin_jobs::Job;   // brings .dispatch() and .pending()

SendInvoice { order_id: 7 }.dispatch()?;                              // as soon as possible
SendInvoice { order_id: 7 }.pending().delay(300).dispatch()?;         // in 5 minutes
SendInvoice { order_id: 7 }.pending().at(unix_timestamp).dispatch()?; // at a time
SendInvoice { order_id: 7 }.pending().on_queue("mail").priority(1).dispatch()?;
SendInvoice { order_id: 7 }.pending().max_attempts(10).timeout(120).dispatch()?;
```

In a controller, answer `202 Accepted` when the work happens later:

```rust
pub fn send(req: &Request, params: &Params) -> Result<Response, ThulaniError> {
    let order = Order::find_or_fail(params.parse("id")?)?;
    policies::authorize(req, Ability::Update, &order)?;
    let job_id = SendInvoice { order_id: order.id.unwrap_or(0) }.dispatch()?;
    Ok(Response::json(Status::ACCEPTED, &serde_json::json!({ "job_id": job_id })))
}
```

### Together with your data: `dispatch_on`

```rust
Db::transaction(|tx| {
    let order = Order::force_create(&attrs)?;
    SendInvoice { order_id: order.id.unwrap_or(0) }.dispatch_on(tx)?;
    Ok(order)
})?;
```

The job is saved in the same transaction. Workers see it only after the
commit, and if anything fails it disappears with the order. This is the
safe default when a job belongs to a database change. Observers get the
connection as `ex` for exactly this reason (chapter 13).

## 14.3 The worker

```sh
cargo run -- queue:work                       # every queue, forever (Ctrl-C to stop)
cargo run -- queue:work --once                # one round, then exit (handy in tests)
cargo run -- queue:work --queues mail         # only the mail queue
cargo run -- queue:work --queues 'critical,*' # critical first, then every other queue
cargo run -- queue:work --concurrency 8       # 8 jobs in parallel
```

Without `--queues`, the worker serves every queue that is not paused. With
a list, earlier queues go first; later ones run when the earlier ones are
empty.

The worker is the same binary as the API. In production you run it as a
second process (chapter 18). Run as many workers as you like, on as many
machines as you like: each job is claimed by exactly one of them.

## 14.4 Errors and retries

| What happens in `run` | Result |
|---|---|
| `Ok(())` | succeeded |
| `Err(JobError::retry(e))` or `?` on an ORM error | tried again later, up to `MAX_ATTEMPTS` |
| `Err(JobError::permanent("why"))` | failed now, no more tries |
| a panic | caught; counts as a retryable failure, stack trace stored |
| longer than `TIMEOUT_SECS` | the worker stops waiting, retries; `ctx.is_cancelled()` turns true |

Default waits between tries: 30 s, 2 min, 10 min. Change it per job:

```rust
use fornthulani_plugin_jobs::Backoff;

impl Job for SendInvoice {
    const NAME: &'static str = "send_invoice";
    const QUEUE: &'static str = "mail";
    const MAX_ATTEMPTS: u32 = 5;
    const TIMEOUT_SECS: u64 = 30;

    fn backoff() -> Backoff {
        Backoff::exponential(10).max(3600).jitter(true)
    }

    fn on_failure(&self, error: &JobError, ctx: &JobContext<'_>) {
        fornthulani_plugin_log::error!("invoice job {} failed for good: {error}", ctx.job_id);
    }

    fn run(&self, ctx: &JobContext<'_>) -> Result<(), JobError> { /* ... */ Ok(()) }
}
```

**Jobs can run twice** (for example when a worker machine dies in the
middle). Write them so that a second run does no harm: check
`if order.invoice_sent_at.is_some() { return Ok(()); }` first.

## 14.5 Failed jobs

```sh
cargo run -- queue:status          # pending / running / failed per queue
cargo run -- queue:failed          # failed jobs with their error
cargo run -- queue:retry 42        # try job 42 once more
cargo run -- queue:retry all
cargo run -- queue:forget 42       # delete it
cargo run -- queue:flush           # remove old finished jobs
cargo run -- queue:pause mail      # stop taking jobs from a queue
cargo run -- queue:resume mail
cargo run -- queue:monitor         # live view
```

## 14.6 Unique jobs

Only one pending "rebuild the search index for shop 3":

```rust
let shop_id = 3;
RebuildIndex { shop_id }.pending().unique(&format!("index:{shop_id}")).dispatch()?;
```

A second dispatch while the first is still pending returns the same job
id instead of queuing a duplicate. `unique_for(60)` means "at most one per
60 seconds".

## 14.7 Batches and chains

```rust
use fornthulani_plugin_jobs::{Batch, Chain};

// many jobs at once, with progress
let batch_id = Batch::new()
    .add_job(ResizeImage { id: 1 })
    .add_job(ResizeImage { id: 2 })
    .dispatch()?;
let info = Batch::find(batch_id)?;   // Option<BatchInfo>: total, pending, failed, status()

// one after another: the next starts only when the previous succeeded
Chain::new()
    .then(ChargeCard { order_id })
    .then(SendReceipt { order_id })
    .then_pending(AskForReview { order_id }.pending().delay(86_400)) // a day later
    .dispatch()?;
```

If a job in a chain fails for good, the rest does not run. `queue:retry`
on the failed job continues the chain from there.

## 14.8 Jobs that write a lot: `TRANSACTION`

```rust
impl Job for CloseMonth {
    const NAME: &'static str = "close_month";
    const TRANSACTION: bool = true;   // commit on Ok, roll back on any error or panic

    fn run(&self, ctx: &JobContext<'_>) -> Result<(), JobError> {
        let db = ctx.db();            // the open transaction
        Invoice::create_on(db, &serde_json::json!({ "month": self.month }))?;
        Ok(())
    }
}
```

## 14.9 Scheduling (cron)

Recurring tasks are listed in `src/jobs/mod.rs`:

```rust
pub fn schedule() -> Schedule {
    Schedule::new()
        .job("cleanup", "every 10 minutes", || Cleanup {})
        .job("digest", "0 8 * * 1-5", || SendDigest {})          // 08:00 UTC, Monday to Friday
        .job("backup", "daily", || Backup {}).only_in(&["production"])
}
```

Expressions:

| Expression | Means |
|---|---|
| `every minute`, `every 5 minutes` | |
| `hourly`, `every 6 hours` | at minute 0 |
| `daily`, `every 2 days` | at 00:00 UTC |
| `0 3 * * *` | cron: minute hour day month weekday, **UTC** |
| `*/15 9-17 * * 1-5` | every 15 min, 09:00 to 17:59, Monday to Friday |

There is no "daily at 13:00" form; use cron (`0 13 * * *`).

The scheduler does not run by itself. Call it **every minute** from cron
or a systemd timer:

```cron
* * * * * cd /srv/shop && ./shop schedule:run >> storage/logs/schedule.log 2>&1
```

`schedule:run` only queues the jobs that are due; a worker runs them. It
is safe to call on several machines: each task fires once per minute.

```sh
cargo run -- schedule:list   # what runs when
```

Turn tasks off without a deploy: `JOBS_SCHEDULE_ENABLED=false` or
`JOBS_SCHEDULE_DISABLED=backup,digest`.

## 14.10 Configuration

```toml
[jobs]
default_queue = "default"
poll_interval_ms = 500      # how often an idle worker looks for work
max_concurrency = 4         # jobs in parallel per worker
default_max_attempts = 3
default_timeout_secs = 60
schedule_enabled = true
```

Each key can be overridden with `JOBS_<KEY>`, for example
`JOBS_MAX_CONCURRENCY=16`.

## 14.11 When to use a real broker

A database queue is perfect for emails, images, exports and webhooks, up
to hundreds of jobs per second. If you need thousands per second, or jobs
shared between services written in other languages, use a broker such as
RabbitMQ, SQS or Redis. The rest of your app stays the same.

Next: [Logging](15-logging.md).
