//! The worker: claims ready jobs and runs them, `max_concurrency` at a time.
//!
//! Every run happens on its own thread so the worker can enforce the
//! timeout. Rust cannot kill a thread: on timeout the run is *abandoned*
//! (its `JobContext::is_cancelled()` turns true, the job is rescheduled or
//! failed) and the thread is left to finish or notice the flag.

use crate::backoff::Backoff;
use crate::config::config;
use crate::job::{
    DbRef, EventKind, JobContext, JobDef, JobError, JobEvent, emit, lookup, shared_connection,
};
use crate::store::{self, ClaimedJob};
use crate::util::now_unix;
use fornthulani_plugin_orm::{Db, OrmError, OrmResult};
use std::any::Any;
use std::cell::RefCell;
use std::panic::{self, AssertUnwindSafe};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Arc, Once};
use std::time::{Duration, Instant};

const REAP_EVERY: Duration = Duration::from_secs(15);

/// What a worker did.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct WorkerStats {
    pub processed: u64,
    pub succeeded: u64,
    /// Failed runs that were put back for another attempt.
    pub retried: u64,
    /// Jobs that failed for good.
    pub failed: u64,
}

#[derive(Default)]
struct Counters {
    processed: AtomicU64,
    succeeded: AtomicU64,
    retried: AtomicU64,
    failed: AtomicU64,
}

pub struct Worker {
    queues: Vec<String>,
    concurrency: usize,
    once: bool,
    stop: Arc<AtomicBool>,
}

impl Default for Worker {
    fn default() -> Self {
        Self::new()
    }
}

impl Worker {
    /// Serves **every queue** (`"*"`) with the configured concurrency.
    /// Use [`Worker::queues`] to serve only some, in priority order.
    pub fn new() -> Self {
        let cfg = config();
        Worker {
            queues: vec![crate::store::ANY_QUEUE.to_string()],
            concurrency: cfg.max_concurrency.max(1) as usize,
            once: false,
            stop: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Queues to serve, **highest priority first**: a lower queue is only
    /// looked at when the ones before it have nothing ready. `"*"` means
    /// every queue, e.g. `["critical", "*"]`.
    pub fn queues<I, S>(mut self, queues: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        let q: Vec<String> = queues.into_iter().map(Into::into).collect();
        if !q.is_empty() {
            self.queues = q;
        }
        self
    }

    pub fn concurrency(mut self, n: usize) -> Self {
        self.concurrency = n.max(1);
        self
    }

    /// Process at most `batch_size` jobs (or until nothing is ready) and
    /// return, for cron-driven workers.
    pub fn once(mut self, yes: bool) -> Self {
        self.once = yes;
        self
    }

    /// Set this to `true` to stop after the current jobs finish.
    pub fn stop_handle(&self) -> Arc<AtomicBool> {
        Arc::clone(&self.stop)
    }

    /// Run until stopped (never, by default) or, with `once`, until the
    /// batch is done.
    pub fn run(self) -> OrmResult<WorkerStats> {
        install_panic_hook();
        Db::get()?; // fail early and clearly if there is no database
        let cfg = config();
        let counters = Arc::new(Counters::default());
        let budget = Arc::new(AtomicU64::new(u64::from(cfg.batch_size)));
        let poll = Duration::from_millis(cfg.poll_interval_ms.max(1));

        let mut handles = Vec::new();
        for i in 0..self.concurrency {
            let queues = self.queues.clone();
            let stop = Arc::clone(&self.stop);
            let counters = Arc::clone(&counters);
            let budget = Arc::clone(&budget);
            let once = self.once;
            let h = std::thread::Builder::new()
                .name(format!("jobs-worker-{i}"))
                .spawn(move || worker_loop(i, &queues, &stop, &counters, &budget, once, poll))
                .map_err(|e| OrmError::Db(format!("cannot start worker thread: {e}")))?;
            handles.push(h);
        }
        for h in handles {
            let _ = h.join();
        }
        Ok(WorkerStats {
            processed: counters.processed.load(Ordering::SeqCst),
            succeeded: counters.succeeded.load(Ordering::SeqCst),
            retried: counters.retried.load(Ordering::SeqCst),
            failed: counters.failed.load(Ordering::SeqCst),
        })
    }
}

fn worker_loop(
    index: usize,
    queues: &[String],
    stop: &AtomicBool,
    counters: &Counters,
    budget: &AtomicU64,
    once: bool,
    poll: Duration,
) {
    let mut last_reap: Option<Instant> = None;
    while !stop.load(Ordering::SeqCst) {
        if index == 0 && last_reap.is_none_or(|t| t.elapsed() >= REAP_EVERY) {
            last_reap = Some(Instant::now());
            match Db::get().and_then(|c| store::reap_stale(c.as_executor(), now_unix())) {
                Ok(0) => {}
                Ok(n) => eprintln!("[jobs] recovered {n} job(s) from lost workers"),
                Err(e) => eprintln!("[jobs] cannot recover stale jobs: {e}"),
            }
        }
        if once && !take_one(budget) {
            break;
        }

        let claimed =
            Db::get().and_then(|c| store::claim_next(c.as_executor(), queues, now_unix()));
        match claimed {
            Ok(Some(job)) => process(job, counters),
            Ok(None) => {
                if once {
                    break;
                }
                std::thread::sleep(poll);
            }
            Err(e) => {
                eprintln!("[jobs] cannot claim a job: {e}");
                if once {
                    break;
                }
                std::thread::sleep(poll.max(Duration::from_secs(1)));
            }
        }
    }
}

// ----------------------------------------------------------------------
// running one job
// ----------------------------------------------------------------------

struct RunInfo {
    job_id: i64,
    attempt: u32,
    max_attempts: u32,
    queue: String,
}

struct RunResult {
    result: Result<(), JobError>,
    trace: Option<String>,
}

thread_local! {
    static TRACE: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// Remember where a panic happened so the failed job can store a trace.
fn install_panic_hook() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        let previous = panic::take_hook();
        panic::set_hook(Box::new(move |info| {
            let bt = std::backtrace::Backtrace::force_capture();
            TRACE.with(|t| *t.borrow_mut() = Some(format!("{info}\n{bt}")));
            previous(info);
        }));
    });
}

fn panic_message(p: &(dyn Any + Send)) -> String {
    if let Some(s) = p.downcast_ref::<&str>() {
        (*s).to_string()
    } else if let Some(s) = p.downcast_ref::<String>() {
        s.clone()
    } else {
        "job panicked".to_string()
    }
}

fn execute(
    def: JobDef,
    info: &RunInfo,
    payload: &str,
    cancel: &AtomicBool,
) -> Result<(), JobError> {
    if def.transaction {
        let mut job_err: Option<JobError> = None;
        let r = Db::transaction(|tx| {
            let ctx = JobContext {
                job_id: info.job_id,
                attempt: info.attempt,
                max_attempts: info.max_attempts,
                queue: &info.queue,
                db: DbRef::Tx(tx),
                cancel,
            };
            match (def.run)(payload, &ctx) {
                Ok(()) => Ok(()),
                Err(e) => {
                    job_err = Some(e);
                    // forces the rollback
                    Err(OrmError::Invalid(
                        "job failed: transaction rolled back".into(),
                    ))
                }
            }
        });
        match (r, job_err) {
            (_, Some(e)) => Err(e),
            (Ok(()), None) => Ok(()),
            (Err(e), None) => Err(JobError::from(e)),
        }
    } else {
        let conn = shared_connection().map_err(JobError::from)?;
        let ctx = JobContext {
            job_id: info.job_id,
            attempt: info.attempt,
            max_attempts: info.max_attempts,
            queue: &info.queue,
            db: DbRef::Conn(conn),
            cancel,
        };
        (def.run)(payload, &ctx)
    }
}

/// Run on a helper thread; give up after the job's timeout.
fn run_with_timeout(
    def: JobDef,
    info: RunInfo,
    payload: String,
    timeout: Duration,
    cancel: &Arc<AtomicBool>,
) -> RunResult {
    let (tx, rx) = mpsc::channel::<RunResult>();
    let flag = Arc::clone(cancel);
    let spawned = std::thread::Builder::new()
        .name(format!("job-{}", info.job_id))
        .spawn(move || {
            let outcome =
                panic::catch_unwind(AssertUnwindSafe(|| execute(def, &info, &payload, &flag)));
            let msg = match outcome {
                Ok(result) => RunResult {
                    result,
                    trace: None,
                },
                Err(p) => RunResult {
                    result: Err(JobError::Retryable(format!(
                        "panic: {}",
                        panic_message(&*p)
                    ))),
                    trace: TRACE.with(|t| t.borrow_mut().take()),
                },
            };
            let _ = tx.send(msg);
        });
    if let Err(e) = spawned {
        return RunResult {
            result: Err(JobError::Retryable(format!("cannot start job thread: {e}"))),
            trace: None,
        };
    }
    match rx.recv_timeout(timeout) {
        Ok(r) => r,
        Err(RecvTimeoutError::Timeout) => {
            cancel.store(true, Ordering::SeqCst);
            RunResult {
                result: Err(JobError::Retryable(format!(
                    "timed out after {}s",
                    timeout.as_secs()
                ))),
                trace: None,
            }
        }
        Err(RecvTimeoutError::Disconnected) => RunResult {
            result: Err(JobError::Retryable("job thread ended unexpectedly".into())),
            trace: None,
        },
    }
}

/// Run a hook; a panicking hook must not take the worker down.
fn guarded(what: &str, f: impl FnOnce()) {
    if panic::catch_unwind(AssertUnwindSafe(f)).is_err() {
        eprintln!("[jobs] {what} hook panicked (ignored)");
    }
}

fn process(job: ClaimedJob, counters: &Counters) {
    let cfg = config();
    let started = Instant::now();
    counters.processed.fetch_add(1, Ordering::SeqCst);

    let Some(def) = lookup(&job.name) else {
        let msg = format!(
            "no handler registered for job `{}` (call jobs::register::<T>() in this process)",
            job.name
        );
        finish_error(
            &job,
            None,
            JobError::Retryable(msg),
            None,
            Backoff::default(),
            started,
            counters,
        );
        return;
    };

    let cancel = Arc::new(AtomicBool::new(false));
    let info = RunInfo {
        job_id: job.id,
        attempt: job.attempts,
        max_attempts: job.max_attempts,
        queue: job.queue.clone(),
    };
    let run = run_with_timeout(
        def,
        info,
        job.payload.clone(),
        Duration::from_secs(job.timeout_secs.max(1)),
        &cancel,
    );
    let duration_ms = started.elapsed().as_millis() as u64;

    match run.result {
        Ok(()) => match Db::transaction(|tx| store::mark_succeeded(tx, &job, duration_ms)) {
            Ok(()) => {
                counters.succeeded.fetch_add(1, Ordering::SeqCst);
                if duration_ms >= cfg.slow_job_threshold_ms {
                    eprintln!(
                        "[jobs] slow job #{} {} ({}) took {duration_ms}ms",
                        job.id, job.name, job.queue
                    );
                }
                emit(EventKind::Success, &event(&job, duration_ms, None));
            }
            Err(e) => eprintln!(
                "[jobs] job #{} ran but could not be marked succeeded: {e}",
                job.id
            ),
        },
        Err(err) => finish_error(
            &job,
            Some(def),
            err,
            run.trace,
            (def.backoff)(),
            started,
            counters,
        ),
    }
}

fn event(job: &ClaimedJob, duration_ms: u64, error: Option<String>) -> JobEvent {
    JobEvent {
        job_id: job.id,
        name: job.name.clone(),
        queue: job.queue.clone(),
        attempt: job.attempts,
        duration_ms,
        error,
    }
}

/// A run failed: reschedule it or fail it for good.
fn finish_error(
    job: &ClaimedJob,
    def: Option<JobDef>,
    err: JobError,
    trace: Option<String>,
    backoff: Backoff,
    started: Instant,
    counters: &Counters,
) {
    let duration_ms = started.elapsed().as_millis() as u64;
    let message = err.message().to_string();
    let will_retry = matches!(err, JobError::Retryable(_)) && job.attempts < job.max_attempts;

    // hooks get a plain-connection context
    let cancel = AtomicBool::new(false);
    let hook_ctx = shared_connection().ok().map(|conn| JobContext {
        job_id: job.id,
        attempt: job.attempts,
        max_attempts: job.max_attempts,
        queue: &job.queue,
        db: DbRef::Conn(conn),
        cancel: &cancel,
    });

    if will_retry {
        let delay = backoff.delay_secs(job.attempts);
        // The hook runs BEFORE the job becomes claimable again, so another
        // worker can never start the next attempt ahead of it.
        if let (Some(def), Some(ctx)) = (def, &hook_ctx) {
            guarded("on_retry", || {
                (def.on_retry)(&job.payload, job.attempts, ctx)
            });
        }
        match Db::get().and_then(|c| store::reschedule(c.as_executor(), job, delay, &message)) {
            Ok(()) => {
                counters.retried.fetch_add(1, Ordering::SeqCst);
                eprintln!(
                    "[jobs] job #{} {} failed (attempt {}/{}): {message}; retrying in {delay}s",
                    job.id, job.name, job.attempts, job.max_attempts
                );
            }
            Err(e) => eprintln!("[jobs] job #{} could not be rescheduled: {e}", job.id),
        }
        return;
    }

    match Db::transaction(|tx| store::mark_failed(tx, job, &message, trace.as_deref(), duration_ms))
    {
        Ok(()) => {
            counters.failed.fetch_add(1, Ordering::SeqCst);
            eprintln!(
                "[jobs] job #{} {} FAILED for good (attempt {}/{}): {message}",
                job.id, job.name, job.attempts, job.max_attempts
            );
            if let (Some(def), Some(ctx)) = (def, &hook_ctx) {
                guarded("on_failure", || (def.on_failure)(&job.payload, &err, ctx));
            }
            emit(EventKind::Failure, &event(job, duration_ms, Some(message)));
        }
        Err(e) => eprintln!("[jobs] job #{} could not be marked failed: {e}", job.id),
    }
}

/// Atomically take one unit from `budget`; `false` when it is already 0.
fn take_one(budget: &AtomicU64) -> bool {
    let mut cur = budget.load(Ordering::SeqCst);
    loop {
        let Some(next) = cur.checked_sub(1) else {
            return false;
        };
        match budget.compare_exchange_weak(cur, next, Ordering::SeqCst, Ordering::SeqCst) {
            Ok(_) => return true,
            Err(actual) => cur = actual,
        }
    }
}
