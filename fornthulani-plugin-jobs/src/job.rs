//! The `Job` trait, its context, the registry and global event listeners.

use crate::backoff::Backoff;
use crate::config::{JobsConfig, config};
use fornthulani_plugin_orm::{Connection, Db, Executor, OrmError};
use serde::Serialize;
use serde::de::DeserializeOwned;
use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::fmt;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, RwLock};

// ----------------------------------------------------------------------
// errors
// ----------------------------------------------------------------------

/// How a job failed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobError {
    /// Try again later (per the job's backoff) until `MAX_ATTEMPTS`.
    Retryable(String),
    /// Do not retry: the job is marked failed immediately.
    Permanent(String),
}

impl JobError {
    pub fn retry(msg: impl fmt::Display) -> Self {
        JobError::Retryable(msg.to_string())
    }

    pub fn permanent(msg: impl fmt::Display) -> Self {
        JobError::Permanent(msg.to_string())
    }

    pub fn message(&self) -> &str {
        match self {
            JobError::Retryable(m) | JobError::Permanent(m) => m,
        }
    }
}

impl fmt::Display for JobError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            JobError::Retryable(m) => write!(f, "retryable: {m}"),
            JobError::Permanent(m) => write!(f, "permanent: {m}"),
        }
    }
}

impl std::error::Error for JobError {}

/// Database errors inside a job are usually transient: retry.
impl From<OrmError> for JobError {
    fn from(e: OrmError) -> Self {
        JobError::Retryable(e.to_string())
    }
}

// ----------------------------------------------------------------------
// context
// ----------------------------------------------------------------------

pub(crate) enum DbRef<'a> {
    Conn(Arc<dyn Connection>),
    Tx(&'a dyn Executor),
}

/// What a running job can see.
pub struct JobContext<'a> {
    pub job_id: i64,
    /// 1 on the first run.
    pub attempt: u32,
    pub max_attempts: u32,
    pub queue: &'a str,
    pub(crate) db: DbRef<'a>,
    pub(crate) cancel: &'a AtomicBool,
}

impl JobContext<'_> {
    /// The database for this run. For jobs with `TRANSACTION = true` this
    /// is the open transaction (use `Model::create_on(ctx.db(), ..)`);
    /// otherwise the shared connection. Global `Model::create(..)` calls
    /// also work in non-transactional jobs.
    pub fn db(&self) -> &dyn Executor {
        match &self.db {
            DbRef::Conn(c) => c.as_executor(),
            DbRef::Tx(t) => *t,
        }
    }

    /// Set when the worker gave up on this run (timeout). Long jobs should
    /// check it and return.
    pub fn is_cancelled(&self) -> bool {
        self.cancel.load(Ordering::Relaxed)
    }

    pub fn config(&self) -> JobsConfig {
        config()
    }

    /// Your application's configuration, registered with [`set_app_config`].
    pub fn app_config<T: Any + Send + Sync>(&self) -> Option<Arc<T>> {
        app_config::<T>()
    }
}

type AnyMap = HashMap<TypeId, Arc<dyn Any + Send + Sync>>;
static APP_CONFIG: RwLock<Option<AnyMap>> = RwLock::new(None);

/// Make a value (your app's `Config`, an API client, ...) available to
/// jobs through `ctx.app_config::<T>()`. One value per type.
pub fn set_app_config<T: Any + Send + Sync>(value: T) {
    let mut g = APP_CONFIG.write().unwrap_or_else(|e| e.into_inner());
    g.get_or_insert_with(HashMap::new)
        .insert(TypeId::of::<T>(), Arc::new(value));
}

pub fn app_config<T: Any + Send + Sync>() -> Option<Arc<T>> {
    let g = APP_CONFIG.read().unwrap_or_else(|e| e.into_inner());
    let any = g.as_ref()?.get(&TypeId::of::<T>())?.clone();
    any.downcast::<T>().ok()
}

// ----------------------------------------------------------------------
// the trait
// ----------------------------------------------------------------------

/// What to do when a job with the same unique key is already pending.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UniqueMode {
    /// Keep the existing job; the new dispatch returns its id.
    Ignore,
    /// Overwrite the pending job's payload and schedule with the new one.
    Replace,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UniqueScope {
    /// One job per key across all queues.
    Global,
    /// One job per key *per queue*.
    Queue,
}

/// A background job: a serialisable struct with a `run` method.
///
/// ```ignore
/// #[derive(Serialize, Deserialize)]
/// struct SendWelcome { user_id: i64 }
///
/// impl Job for SendWelcome {
///     const NAME: &'static str = "send_welcome";
///     const QUEUE: &'static str = "mail";
///     fn run(&self, ctx: &JobContext) -> Result<(), JobError> {
///         let user = User::find_or_fail(self.user_id)?;       // OrmError -> retry
///         mailer::send(&user).map_err(JobError::retry)?;
///         Ok(())
///     }
/// }
/// // at startup:  jobs::register::<SendWelcome>();
/// // anywhere:    SendWelcome { user_id: 7 }.dispatch()?;
/// ```
pub trait Job: Serialize + DeserializeOwned + Sized + 'static {
    /// Stable name stored with every queued job. **Never rename it while
    /// jobs of this type are queued.**
    const NAME: &'static str;
    /// Queue name; empty = the configured `default_queue`.
    const QUEUE: &'static str = "";
    /// Total attempts; 0 = the configured `default_max_attempts` (3).
    const MAX_ATTEMPTS: u32 = 0;
    /// Seconds before the worker gives up on a run; 0 = configured
    /// `default_timeout_secs` (60).
    const TIMEOUT_SECS: u64 = 0;
    /// Lower runs first.
    const PRIORITY: i32 = 0;
    /// Run inside a database transaction (committed on `Ok`, rolled back
    /// on any error or panic). Use `ctx.db()` for the writes.
    const TRANSACTION: bool = false;
    /// Seconds a unique key is held (0 = until the job finishes).
    const UNIQUE_FOR_SECS: u64 = 0;
    const UNIQUE_MODE: UniqueMode = UniqueMode::Ignore;
    const UNIQUE_SCOPE: UniqueScope = UniqueScope::Global;

    fn run(&self, ctx: &JobContext<'_>) -> Result<(), JobError>;

    /// Delay schedule between attempts (default 30 s, 120 s, 600 s).
    fn backoff() -> Backoff {
        Backoff::default()
    }

    /// Return a key to make this job unique while pending.
    fn unique_key(&self) -> Option<String> {
        None
    }

    fn before_run(&self, _ctx: &JobContext<'_>) {}
    /// After a successful run.
    fn after_run(&self, _ctx: &JobContext<'_>) {}
    /// After the final failure (no retries left, or permanent).
    fn on_failure(&self, _err: &JobError, _ctx: &JobContext<'_>) {}
    /// When a failed run is going to be retried; `attempt` = runs so far.
    fn on_retry(&self, _attempt: u32, _ctx: &JobContext<'_>) {}

    /// Start a customisable dispatch (`.delay(30).on_queue("x")...`).
    fn pending(self) -> crate::dispatch::PendingDispatch<Self> {
        crate::dispatch::PendingDispatch::new(self)
    }

    /// Queue this job now. Returns its id.
    fn dispatch(self) -> Result<i64, OrmError> {
        self.pending().dispatch()
    }

    /// Queue this job inside a transaction: the row becomes visible to
    /// workers only when the transaction commits.
    fn dispatch_on(self, tx: &dyn Executor) -> Result<i64, OrmError> {
        self.pending().dispatch_on(tx)
    }
}

// ----------------------------------------------------------------------
// registry (type-erased handlers, looked up by `Job::NAME`)
// ----------------------------------------------------------------------

#[derive(Clone, Copy)]
pub(crate) struct JobDef {
    pub run: fn(&str, &JobContext<'_>) -> Result<(), JobError>,
    pub on_failure: fn(&str, &JobError, &JobContext<'_>),
    pub on_retry: fn(&str, u32, &JobContext<'_>),
    pub backoff: fn() -> Backoff,
    pub transaction: bool,
}

fn run_erased<J: Job>(payload: &str, ctx: &JobContext<'_>) -> Result<(), JobError> {
    let job: J = serde_json::from_str(payload)
        .map_err(|e| JobError::Permanent(format!("cannot decode payload: {e}")))?;
    job.before_run(ctx);
    job.run(ctx)?;
    job.after_run(ctx);
    Ok(())
}

fn failure_erased<J: Job>(payload: &str, err: &JobError, ctx: &JobContext<'_>) {
    if let Ok(job) = serde_json::from_str::<J>(payload) {
        job.on_failure(err, ctx);
    }
}

fn retry_erased<J: Job>(payload: &str, attempt: u32, ctx: &JobContext<'_>) {
    if let Ok(job) = serde_json::from_str::<J>(payload) {
        job.on_retry(attempt, ctx);
    }
}

static REGISTRY: RwLock<Option<HashMap<&'static str, JobDef>>> = RwLock::new(None);

/// Tell the worker how to run jobs of type `J`. Call once per job type at
/// startup, in the process that runs `queue:work` (dispatching does not
/// need it).
pub fn register<J: Job>() {
    let def = JobDef {
        run: run_erased::<J>,
        on_failure: failure_erased::<J>,
        on_retry: retry_erased::<J>,
        backoff: J::backoff,
        transaction: J::TRANSACTION,
    };
    let mut g = REGISTRY.write().unwrap_or_else(|e| e.into_inner());
    g.get_or_insert_with(HashMap::new).insert(J::NAME, def);
}

pub(crate) fn lookup(name: &str) -> Option<JobDef> {
    let g = REGISTRY.read().unwrap_or_else(|e| e.into_inner());
    g.as_ref()?.get(name).copied()
}

/// Names of the registered job types.
pub fn registered() -> Vec<&'static str> {
    let g = REGISTRY.read().unwrap_or_else(|e| e.into_inner());
    let mut v: Vec<_> = g
        .as_ref()
        .map(|m| m.keys().copied().collect())
        .unwrap_or_default();
    v.sort_unstable();
    v
}

pub(crate) fn shared_connection() -> Result<Arc<dyn Connection>, OrmError> {
    Db::get()
}

// ----------------------------------------------------------------------
// global listeners
// ----------------------------------------------------------------------

/// Passed to global listeners.
#[derive(Debug, Clone)]
pub struct JobEvent {
    /// 0 for `before_dispatch` (not assigned yet).
    pub job_id: i64,
    pub name: String,
    pub queue: String,
    /// Runs so far (0 when dispatching).
    pub attempt: u32,
    pub duration_ms: u64,
    /// Set for failures.
    pub error: Option<String>,
}

type Listener = Arc<dyn Fn(&JobEvent) + Send + Sync>;

#[derive(Default)]
struct Listeners {
    on_success: Vec<Listener>,
    on_failure: Vec<Listener>,
    before_dispatch: Vec<Listener>,
    after_dispatch: Vec<Listener>,
}

static LISTENERS: RwLock<Option<Listeners>> = RwLock::new(None);

fn add(f: impl FnOnce(&mut Listeners)) {
    let mut g = LISTENERS.write().unwrap_or_else(|e| e.into_inner());
    f(g.get_or_insert_with(Listeners::default));
}

/// A job finished successfully.
pub fn on_success(f: impl Fn(&JobEvent) + Send + Sync + 'static) {
    add(|l| l.on_success.push(Arc::new(f)));
}
/// A job failed for good (retries exhausted or permanent).
pub fn on_failure(f: impl Fn(&JobEvent) + Send + Sync + 'static) {
    add(|l| l.on_failure.push(Arc::new(f)));
}
pub fn before_dispatch(f: impl Fn(&JobEvent) + Send + Sync + 'static) {
    add(|l| l.before_dispatch.push(Arc::new(f)));
}
pub fn after_dispatch(f: impl Fn(&JobEvent) + Send + Sync + 'static) {
    add(|l| l.after_dispatch.push(Arc::new(f)));
}

#[derive(Clone, Copy)]
pub(crate) enum EventKind {
    Success,
    Failure,
    BeforeDispatch,
    AfterDispatch,
}

/// Listener panics are contained: they must not kill a worker or break a
/// dispatch.
pub(crate) fn emit(kind: EventKind, event: &JobEvent) {
    let list: Vec<Listener> = {
        let g = LISTENERS.read().unwrap_or_else(|e| e.into_inner());
        match g.as_ref() {
            None => return,
            Some(l) => match kind {
                EventKind::Success => l.on_success.clone(),
                EventKind::Failure => l.on_failure.clone(),
                EventKind::BeforeDispatch => l.before_dispatch.clone(),
                EventKind::AfterDispatch => l.after_dispatch.clone(),
            },
        }
    };
    for f in list {
        let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(event)));
        if r.is_err() {
            eprintln!("[jobs] an event listener panicked (ignored)");
        }
    }
}
