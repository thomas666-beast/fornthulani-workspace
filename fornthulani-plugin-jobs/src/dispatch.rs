//! Putting jobs on the queue: single, delayed, unique, batched.

use crate::config::config;
use crate::job::{EventKind, Job, JobEvent, UniqueMode, UniqueScope, emit};
use crate::store::{self, BatchInfo};
use crate::util::{iso, now_unix, ri, rs};
use fornthulani_plugin_orm::{Db, Executor, OrmError, OrmResult, Query, SqlValue};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone)]
pub struct UniqueSpec {
    /// Already scoped (`queue:key` for per-queue uniqueness).
    pub key: String,
    /// 0 = held until the job finishes.
    pub window_secs: u64,
    pub mode: UniqueMode,
}

/// A fully described job row, type-erased. Built by [`PendingDispatch`].
#[derive(Debug, Clone)]
pub struct NewJob {
    pub name: String,
    pub queue: String,
    pub payload: String,
    pub priority: i32,
    pub max_attempts: u32,
    pub timeout_secs: u64,
    /// Unix seconds.
    pub available_at: i64,
    pub unique: Option<UniqueSpec>,
    pub batch_id: Option<i64>,
    /// JSON list of [`ChainLink`]s queued after this job succeeds.
    pub chain: Option<String>,
}

fn valid_queue(q: &str) -> bool {
    !q.is_empty()
        && q.len() <= 100
        && q.chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | ':'))
}

fn kv(k: &str, v: impl Into<SqlValue>) -> (String, SqlValue) {
    (k.to_string(), v.into())
}

/// Insert one job, honouring its unique key. Returns the job id — the
/// existing job's id when the dispatch was de-duplicated.
pub(crate) fn insert(ex: &dyn Executor, job: &NewJob) -> OrmResult<i64> {
    let now = now_unix();
    let now_s = iso(now);

    if let Some(u) = &job.unique {
        // a key held past its window is free again
        Query::new(store::JOBS)
            .where_eq("unique_key", u.key.as_str())
            .where_not_null("unique_until")
            .where_("unique_until", "<", now_s.as_str())
            .update_on(ex, vec![kv("unique_key", SqlValue::Null)])?;

        if let Some(existing) = find_by_key(ex, &u.key)? {
            return replace_or_keep(ex, job, u, existing);
        }
    }

    let (unique_key, unique_until) = match &job.unique {
        Some(u) => (
            SqlValue::Text(u.key.clone()),
            if u.window_secs > 0 {
                SqlValue::Text(iso(now + u.window_secs as i64))
            } else {
                SqlValue::Null
            },
        ),
        None => (SqlValue::Null, SqlValue::Null),
    };
    let mut values = vec![
        kv("queue", job.queue.as_str()),
        kv("name", job.name.as_str()),
        kv("payload", job.payload.as_str()),
        kv("priority", job.priority),
        kv("status", store::PENDING),
        kv("attempts", 0),
        kv("max_attempts", i64::from(job.max_attempts)),
        kv("timeout_secs", job.timeout_secs as i64),
        kv("available_at", iso(job.available_at)),
        kv("unique_key", unique_key),
        kv("unique_until", unique_until),
        kv("batch_id", job.batch_id),
        kv("created_at", now_s.as_str()),
        kv("updated_at", now_s.as_str()),
    ];
    if let Some(chain) = &job.chain {
        values.push(kv("chain", chain.as_str()));
    }
    match Query::new(store::JOBS).insert_returning_on(ex, values) {
        Ok(row) => Ok(ri(&row, "id")),
        // lost a race with a concurrent dispatch of the same key
        Err(OrmError::Constraint(_)) if job.unique.is_some() => {
            let key = job
                .unique
                .as_ref()
                .map(|u| u.key.clone())
                .unwrap_or_default();
            find_by_key(ex, &key)?
                .map(|r| ri(&r, "id"))
                .ok_or_else(|| OrmError::Db("unique job vanished during dispatch".into()))
        }
        Err(e) => Err(e),
    }
}

fn find_by_key(ex: &dyn Executor, key: &str) -> OrmResult<Option<fornthulani_plugin_orm::Row>> {
    Query::new(store::JOBS)
        .where_eq("unique_key", key)
        .first_on(ex)
}

fn replace_or_keep(
    ex: &dyn Executor,
    job: &NewJob,
    u: &UniqueSpec,
    existing: fornthulani_plugin_orm::Row,
) -> OrmResult<i64> {
    let id = ri(&existing, "id");
    // Only a job that has not started can be replaced.
    if u.mode == UniqueMode::Replace && rs(&existing, "status") == store::PENDING {
        Query::new(store::JOBS)
            .where_eq("id", id)
            .where_eq("status", store::PENDING)
            .update_on(
                ex,
                vec![
                    kv("payload", job.payload.as_str()),
                    kv("priority", job.priority),
                    kv("max_attempts", i64::from(job.max_attempts)),
                    kv("timeout_secs", job.timeout_secs as i64),
                    kv("available_at", iso(job.available_at)),
                    kv("updated_at", iso(now_unix())),
                ],
            )?;
    }
    Ok(id)
}

// ----------------------------------------------------------------------
// builder
// ----------------------------------------------------------------------

/// A job on its way to the queue. Obtained with `job.pending()`.
///
/// ```ignore
/// SendReport { id: 3 }
///     .pending()
///     .on_queue("reports")
///     .delay(300)                 // run in 5 minutes
///     .priority(1)                // lower runs first
///     .unique("report-3")         // one pending copy at most
///     .unique_for(60)             // ... for at most 60 s
///     .dispatch()?;
/// ```
pub struct PendingDispatch<J: Job> {
    job: J,
    queue: Option<String>,
    delay_secs: u64,
    at: Option<i64>,
    priority: Option<i32>,
    unique_key: Option<String>,
    unique_for: Option<u64>,
    unique_mode: Option<UniqueMode>,
    unique_scope: Option<UniqueScope>,
    max_attempts: Option<u32>,
    timeout_secs: Option<u64>,
}

impl<J: Job> PendingDispatch<J> {
    pub fn new(job: J) -> Self {
        PendingDispatch {
            job,
            queue: None,
            delay_secs: 0,
            at: None,
            priority: None,
            unique_key: None,
            unique_for: None,
            unique_mode: None,
            unique_scope: None,
            max_attempts: None,
            timeout_secs: None,
        }
    }

    pub fn on_queue(mut self, queue: &str) -> Self {
        self.queue = Some(queue.to_string());
        self
    }

    /// Run no earlier than `secs` from now.
    pub fn delay(mut self, secs: u64) -> Self {
        self.delay_secs = secs;
        self
    }

    /// Run no earlier than this Unix timestamp (seconds).
    pub fn at(mut self, unix_secs: i64) -> Self {
        self.at = Some(unix_secs);
        self
    }

    pub fn priority(mut self, p: i32) -> Self {
        self.priority = Some(p);
        self
    }

    pub fn max_attempts(mut self, n: u32) -> Self {
        self.max_attempts = Some(n);
        self
    }

    pub fn timeout(mut self, secs: u64) -> Self {
        self.timeout_secs = Some(secs);
        self
    }

    /// At most one pending job with this key.
    pub fn unique(mut self, key: &str) -> Self {
        self.unique_key = Some(key.to_string());
        self
    }

    /// Hold the unique key for at most `secs`: "one per 60 s".
    pub fn unique_for(mut self, secs: u64) -> Self {
        self.unique_for = Some(secs);
        self
    }

    /// A duplicate dispatch replaces the pending job instead of being ignored.
    pub fn unique_replace(mut self) -> Self {
        self.unique_mode = Some(UniqueMode::Replace);
        self
    }

    /// The key is unique per queue instead of globally.
    pub fn unique_per_queue(mut self) -> Self {
        self.unique_scope = Some(UniqueScope::Queue);
        self
    }

    pub fn into_new_job(self) -> OrmResult<NewJob> {
        let cfg = config();
        let queue = self
            .queue
            .or_else(|| (!J::QUEUE.is_empty()).then(|| J::QUEUE.to_string()))
            .unwrap_or_else(|| cfg.default_queue.clone());
        if !valid_queue(&queue) {
            return Err(OrmError::Invalid(format!("invalid queue name `{queue}`")));
        }
        let payload = serde_json::to_string(&self.job)
            .map_err(|e| OrmError::Invalid(format!("cannot serialise job `{}`: {e}", J::NAME)))?;

        let key = self.unique_key.or_else(|| self.job.unique_key());
        let unique = match key {
            None => None,
            Some(k) => {
                let scope = self.unique_scope.unwrap_or(J::UNIQUE_SCOPE);
                let key = match scope {
                    UniqueScope::Global => k,
                    UniqueScope::Queue => format!("{queue}:{k}"),
                };
                if key.len() > 255 {
                    return Err(OrmError::Invalid("unique key longer than 255 bytes".into()));
                }
                Some(UniqueSpec {
                    key,
                    window_secs: self.unique_for.unwrap_or(J::UNIQUE_FOR_SECS),
                    mode: self.unique_mode.unwrap_or(J::UNIQUE_MODE),
                })
            }
        };
        let pick = |own: u32, fallback: u32| if own == 0 { fallback } else { own };
        Ok(NewJob {
            name: J::NAME.to_string(),
            queue,
            payload,
            priority: self.priority.unwrap_or(J::PRIORITY),
            max_attempts: self
                .max_attempts
                .unwrap_or_else(|| pick(J::MAX_ATTEMPTS, cfg.default_max_attempts))
                .max(1),
            timeout_secs: self
                .timeout_secs
                .unwrap_or(if J::TIMEOUT_SECS == 0 {
                    cfg.default_timeout_secs
                } else {
                    J::TIMEOUT_SECS
                })
                .max(1),
            available_at: self
                .at
                .unwrap_or_else(|| now_unix() + self.delay_secs as i64),
            unique,
            batch_id: None,
            chain: None,
        })
    }

    /// Queue it. Returns the job id.
    pub fn dispatch(self) -> OrmResult<i64> {
        let conn = Db::get()?;
        self.dispatch_on(conn.as_executor())
    }

    /// Queue it inside `tx`. Workers cannot see the job until the
    /// transaction commits; if it rolls back, the job never existed.
    pub fn dispatch_on(self, tx: &dyn Executor) -> OrmResult<i64> {
        let job = self.into_new_job()?;
        dispatch_new(tx, &job)
    }
}

pub(crate) fn dispatch_new(ex: &dyn Executor, job: &NewJob) -> OrmResult<i64> {
    let mut ev = JobEvent {
        job_id: 0,
        name: job.name.clone(),
        queue: job.queue.clone(),
        attempt: 0,
        duration_ms: 0,
        error: None,
    };
    emit(EventKind::BeforeDispatch, &ev);
    let id = insert(ex, job)?;
    ev.job_id = id;
    emit(EventKind::AfterDispatch, &ev);
    Ok(id)
}

// ----------------------------------------------------------------------
// batches
// ----------------------------------------------------------------------

/// Several jobs tracked together.
///
/// ```ignore
/// let batch_id = Batch::new()
///     .named("import users")
///     .allow_failures(true)
///     .add_job(ImportRow { n: 1 })
///     .add_job(ImportRow { n: 2 })
///     .dispatch()?;
/// let info = Batch::find(batch_id)?.unwrap();
/// info.status();          // Running | Succeeded | Failed
/// ```
///
/// A batch is `Failed` if any job fails for good, unless `allow_failures`.
/// Unique keys are ignored inside batches (the counters would drift).
#[derive(Default)]
pub struct Batch {
    name: Option<String>,
    allow_failures: bool,
    jobs: Vec<OrmResult<NewJob>>,
}

impl Batch {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn named(mut self, name: &str) -> Self {
        self.name = Some(name.to_string());
        self
    }

    pub fn allow_failures(mut self, yes: bool) -> Self {
        self.allow_failures = yes;
        self
    }

    pub fn add_job<J: Job>(self, job: J) -> Self {
        self.add_pending(job.pending())
    }

    /// Add a job with its own delay / queue / priority.
    pub fn add_pending<J: Job>(mut self, p: PendingDispatch<J>) -> Self {
        self.jobs.push(p.into_new_job());
        self
    }

    /// Insert the batch and all its jobs atomically. Returns the batch id.
    pub fn dispatch(self) -> OrmResult<i64> {
        let mut once = Some(self);
        Db::transaction(|tx| match once.take() {
            Some(b) => b.dispatch_on(tx),
            None => Err(OrmError::Invalid("batch dispatched twice".into())),
        })
    }

    pub fn dispatch_on(self, ex: &dyn Executor) -> OrmResult<i64> {
        if self.jobs.is_empty() {
            return Err(OrmError::Invalid("a batch needs at least one job".into()));
        }
        let mut jobs = Vec::with_capacity(self.jobs.len());
        for j in self.jobs {
            let mut j = j?;
            j.unique = None;
            jobs.push(j);
        }
        let total = jobs.len() as i64;
        let row = Query::new(store::BATCHES).insert_returning_on(
            ex,
            vec![
                kv("name", self.name),
                kv("total", total),
                kv("pending", total),
                kv("failed", 0),
                kv("succeeded", 0),
                kv("allow_failures", self.allow_failures),
                kv("created_at", iso(now_unix())),
            ],
        )?;
        let batch_id = ri(&row, "id");
        for mut j in jobs {
            j.batch_id = Some(batch_id);
            dispatch_new(ex, &j)?;
        }
        Ok(batch_id)
    }

    pub fn find(id: i64) -> OrmResult<Option<BatchInfo>> {
        let conn = Db::get()?;
        store::find_batch(conn.as_executor(), id)
    }
}

// ----------------------------------------------------------------------
// chains
// ----------------------------------------------------------------------

/// Longest chain accepted (keeps the stored JSON small and bounded).
pub const MAX_CHAIN_LEN: usize = 100;

/// One job waiting in a chain. Stored as JSON on the previous job's row.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChainLink {
    name: String,
    queue: String,
    payload: String,
    priority: i32,
    max_attempts: u32,
    timeout_secs: u64,
    /// Seconds to wait after the previous job succeeds.
    delay_secs: u64,
}

/// Jobs that run one after another: each starts only after the previous
/// one succeeded. If a job fails for good, the rest never run; retrying
/// it (`queue:retry <id>`) continues the chain.
///
/// ```ignore
/// Chain::new()
///     .then(ChargeCard { order_id })
///     .then(SendReceipt { order_id })
///     .then_pending(AskForReview { order_id }.pending().delay(86_400))
///     .dispatch()?;
/// ```
///
/// Unique keys and batches do not apply to chained jobs.
#[derive(Default)]
pub struct Chain {
    jobs: Vec<OrmResult<NewJob>>,
}

impl Chain {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn then<J: Job>(self, job: J) -> Self {
        self.then_pending(job.pending())
    }

    /// Add a job with its own queue / delay / priority / attempts. A
    /// delay counts from the moment the previous job succeeds.
    pub fn then_pending<J: Job>(mut self, p: PendingDispatch<J>) -> Self {
        self.jobs.push(p.into_new_job());
        self
    }

    /// Queue the first job (the rest travel with it). Returns its id.
    pub fn dispatch(self) -> OrmResult<i64> {
        let conn = Db::get()?;
        self.dispatch_on(conn.as_executor())
    }

    /// Queue inside a transaction, like `PendingDispatch::dispatch_on`.
    pub fn dispatch_on(self, ex: &dyn Executor) -> OrmResult<i64> {
        if self.jobs.is_empty() {
            return Err(OrmError::Invalid("a chain needs at least one job".into()));
        }
        if self.jobs.len() > MAX_CHAIN_LEN {
            return Err(OrmError::Invalid(format!(
                "a chain can hold at most {MAX_CHAIN_LEN} jobs"
            )));
        }
        let now = now_unix();
        let mut jobs = Vec::with_capacity(self.jobs.len());
        for j in self.jobs {
            jobs.push(j?);
        }
        let mut first = jobs.remove(0);
        first.unique = None;
        let links: Vec<ChainLink> = jobs
            .into_iter()
            .map(|j| ChainLink {
                delay_secs: (j.available_at - now).max(0) as u64,
                name: j.name,
                queue: j.queue,
                payload: j.payload,
                priority: j.priority,
                max_attempts: j.max_attempts,
                timeout_secs: j.timeout_secs,
            })
            .collect();
        first.chain = encode_chain(&links)?;
        dispatch_new(ex, &first)
    }
}

fn encode_chain(links: &[ChainLink]) -> OrmResult<Option<String>> {
    if links.is_empty() {
        return Ok(None);
    }
    serde_json::to_string(links)
        .map(Some)
        .map_err(|e| OrmError::Invalid(format!("cannot serialise chain: {e}")))
}

/// Called when a chained job succeeded: queue the next link, carrying
/// the remaining ones.
pub(crate) fn continue_chain(ex: &dyn Executor, chain: &str) -> OrmResult<()> {
    let mut links: Vec<ChainLink> = serde_json::from_str(chain)
        .map_err(|e| OrmError::Invalid(format!("corrupt job chain: {e}")))?;
    if links.is_empty() {
        return Ok(());
    }
    if links.len() > MAX_CHAIN_LEN || !links.iter().all(|l| valid_queue(&l.queue)) {
        return Err(OrmError::Invalid("corrupt job chain".into()));
    }
    let next = links.remove(0);
    let job = NewJob {
        available_at: now_unix() + next.delay_secs.min(10 * 365 * 86_400) as i64,
        name: next.name,
        queue: next.queue,
        payload: next.payload,
        priority: next.priority,
        max_attempts: next.max_attempts.max(1),
        timeout_secs: next.timeout_secs.max(1),
        unique: None,
        batch_id: None,
        chain: encode_chain(&links)?,
    };
    dispatch_new(ex, &job).map(|_| ())
}
