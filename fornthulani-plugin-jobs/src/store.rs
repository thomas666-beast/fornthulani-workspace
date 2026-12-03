//! Tables and the SQL behind the queue. Works on SQLite, PostgreSQL and MySQL / MariaDB:
//! the same schema, and an optimistic compare-and-set claim instead of
//! database-specific locking.

use crate::util::{iso, now_unix, rb, ri, ro, rs};
use fornthulani_plugin_orm::{
    Executor, Migration, OrmError, OrmResult, Query, Row, Schema, SqlValue,
};

pub(crate) const JOBS: &str = "jobs";
pub(crate) const BATCHES: &str = "job_batches";
pub(crate) const QUEUES: &str = "job_queues";
/// Worker queue name that means "every queue" (the default).
pub const ANY_QUEUE: &str = "*";

pub(crate) const PENDING: &str = "pending";
pub(crate) const RUNNING: &str = "running";
pub(crate) const SUCCEEDED: &str = "succeeded";
pub(crate) const FAILED: &str = "failed";

const BATCH_OK: &str =
    "UPDATE job_batches SET pending = pending - 1, succeeded = succeeded + 1 WHERE id = ?";
const BATCH_FAIL: &str =
    "UPDATE job_batches SET pending = pending - 1, failed = failed + 1 WHERE id = ?";
const BATCH_DONE: &str =
    "UPDATE job_batches SET finished_at = ? WHERE id = ? AND pending <= 0 AND finished_at IS NULL";
const BATCH_REOPEN: &str = "UPDATE job_batches SET failed = failed - 1, pending = pending + 1, finished_at = NULL WHERE id = ?";

// ----------------------------------------------------------------------
// schema (add `fornthulani_plugin_jobs::migrations()` to your migrations)
// ----------------------------------------------------------------------

fn up(db: &dyn Executor) -> OrmResult<()> {
    Schema::create(db, JOBS, |t| {
        t.id();
        t.string("queue", 100);
        t.string("name", 190);
        t.text("payload");
        t.integer("priority").default(0);
        t.string("status", 20).default(PENDING);
        t.integer("attempts").default(0);
        t.integer("max_attempts").default(3);
        t.integer("timeout_secs").default(60);
        t.timestamp("available_at");
        t.timestamp("reserved_at").nullable();
        t.timestamp("reserve_expires_at").nullable();
        t.timestamp("finished_at").nullable();
        t.timestamp("failed_at").nullable();
        t.big_integer("duration_ms").nullable();
        t.text("error").nullable();
        t.text("trace").nullable();
        // NULL once the job finishes; NULLs never collide in a UNIQUE index
        t.string("unique_key", 255).nullable().unique();
        t.timestamp("unique_until").nullable();
        t.big_integer("batch_id").nullable();
        t.timestamps();
        t.index(&["queue", "status", "priority", "available_at"]);
        t.index(&["failed_at"]);
        t.index(&["batch_id"]);
    })?;
    Schema::create(db, BATCHES, |t| {
        t.id();
        t.string("name", 190).nullable();
        t.integer("total").default(0);
        t.integer("pending").default(0);
        t.integer("failed").default(0);
        t.integer("succeeded").default(0);
        t.boolean("allow_failures").default(false);
        t.timestamp("created_at").nullable();
        t.timestamp("finished_at").nullable();
    })?;
    Schema::create(db, QUEUES, |t| {
        t.id();
        t.string("name", 100).unique();
        t.boolean("paused").default(false);
    })
}

fn down(db: &dyn Executor) -> OrmResult<()> {
    Schema::drop_if_exists(db, QUEUES)?;
    Schema::drop_if_exists(db, BATCHES)?;
    Schema::drop_if_exists(db, JOBS)
}

fn up_chains(db: &dyn Executor) -> OrmResult<()> {
    Schema::table(db, JOBS, |t| {
        // JSON list of the jobs that run after this one succeeds
        t.text("chain").nullable();
    })
}

fn down_chains(db: &dyn Executor) -> OrmResult<()> {
    Schema::table(db, JOBS, |t| {
        t.drop_column("chain");
    })
}

/// The migrations that create the `jobs`, `job_batches` and `job_queues`
/// tables. Their names sort before any timestamped migration.
pub fn migrations() -> Vec<Migration> {
    vec![
        Migration::new("00000000000001_create_jobs_tables", up, down),
        Migration::new("00000000000002_add_job_chains", up_chains, down_chains),
    ]
}

// ----------------------------------------------------------------------
// claiming and finishing
// ----------------------------------------------------------------------

#[derive(Debug, Clone)]
pub(crate) struct ClaimedJob {
    pub id: i64,
    pub queue: String,
    pub name: String,
    pub payload: String,
    /// Including this run (>= 1).
    pub attempts: u32,
    pub max_attempts: u32,
    pub timeout_secs: u64,
    pub batch_id: Option<i64>,
    /// Jobs to queue when this one succeeds (JSON, see `Chain`).
    pub chain: Option<String>,
}

fn kv(k: &str, v: impl Into<SqlValue>) -> (String, SqlValue) {
    (k.to_string(), v.into())
}

pub(crate) fn paused_queues(ex: &dyn Executor) -> OrmResult<Vec<String>> {
    Ok(Query::new(QUEUES)
        .where_eq("paused", true)
        .get_on(ex)?
        .iter()
        .map(|r| rs(r, "name"))
        .collect())
}

/// Take the best ready job from the first queue (in the given order) that
/// has one: lowest `priority` number first, then oldest. Safe with many
/// workers: the UPDATE only succeeds for the worker that still sees the
/// row as pending with the attempt count it read.
pub(crate) fn claim_next(
    ex: &dyn Executor,
    queues: &[String],
    now: i64,
) -> OrmResult<Option<ClaimedJob>> {
    let paused = paused_queues(ex)?;
    let now_s = iso(now);
    for q in queues {
        if paused.contains(q) {
            continue;
        }
        loop {
            let mut query = Query::new(JOBS).where_eq("status", PENDING);
            query = if q == ANY_QUEUE {
                // every queue that is not paused
                if paused.is_empty() {
                    query
                } else {
                    query.where_not_in("queue", paused.iter().map(String::as_str))
                }
            } else {
                query.where_eq("queue", q.as_str())
            };
            let row = query
                .where_("available_at", "<=", now_s.as_str())
                .order_by("priority", "asc")
                .order_by("available_at", "asc")
                .order_by("id", "asc")
                .first_on(ex)?;
            let Some(row) = row else { break };

            let id = ri(&row, "id");
            let attempts = ri(&row, "attempts");
            let timeout = ri(&row, "timeout_secs").max(1);
            let changed = Query::new(JOBS)
                .where_eq("id", id)
                .where_eq("status", PENDING)
                .where_eq("attempts", attempts)
                .update_on(
                    ex,
                    vec![
                        kv("status", RUNNING),
                        kv("attempts", attempts + 1),
                        kv("reserved_at", now_s.as_str()),
                        // a worker that dies mid-job is detected after this
                        kv("reserve_expires_at", iso(now + timeout + 30)),
                        kv("updated_at", now_s.as_str()),
                    ],
                )?;
            if changed == 1 {
                return Ok(Some(ClaimedJob {
                    id,
                    queue: rs(&row, "queue"),
                    name: rs(&row, "name"),
                    payload: rs(&row, "payload"),
                    attempts: (attempts + 1) as u32,
                    max_attempts: ri(&row, "max_attempts").max(1) as u32,
                    timeout_secs: timeout as u64,
                    batch_id: row.get("batch_id").and_then(|v| v.as_i64()),
                    chain: row
                        .get("chain")
                        .and_then(|v| v.as_str())
                        .filter(|s| !s.is_empty())
                        .map(str::to_string),
                }));
            }
            // someone else took it first: look again
        }
    }
    Ok(None)
}

fn finish_columns(now_s: &str) -> Vec<(String, SqlValue)> {
    vec![
        kv("reserved_at", SqlValue::Null),
        kv("reserve_expires_at", SqlValue::Null),
        // releases the unique key
        kv("unique_key", SqlValue::Null),
        kv("unique_until", SqlValue::Null),
        kv("updated_at", now_s),
    ]
}

pub(crate) fn mark_succeeded(
    ex: &dyn Executor,
    job: &ClaimedJob,
    duration_ms: u64,
) -> OrmResult<()> {
    let now_s = iso(now_unix());
    let mut set = finish_columns(&now_s);
    set.push(kv("status", SUCCEEDED));
    set.push(kv("finished_at", now_s.as_str()));
    set.push(kv("duration_ms", duration_ms as i64));
    set.push(kv("error", SqlValue::Null));
    set.push(kv("trace", SqlValue::Null));
    Query::new(JOBS).where_eq("id", job.id).update_on(ex, set)?;
    if let Some(b) = job.batch_id {
        ex.execute(BATCH_OK, &[SqlValue::Int(b)])?;
        ex.execute(BATCH_DONE, &[SqlValue::Text(now_s), SqlValue::Int(b)])?;
    }
    // same transaction: the next link exists if and only if this one succeeded
    if let Some(chain) = &job.chain {
        crate::dispatch::continue_chain(ex, chain)?;
    }
    Ok(())
}

pub(crate) fn mark_failed(
    ex: &dyn Executor,
    job: &ClaimedJob,
    error: &str,
    trace: Option<&str>,
    duration_ms: u64,
) -> OrmResult<()> {
    let now_s = iso(now_unix());
    let mut set = finish_columns(&now_s);
    set.push(kv("status", FAILED));
    set.push(kv("failed_at", now_s.as_str()));
    set.push(kv("finished_at", now_s.as_str()));
    set.push(kv("duration_ms", duration_ms as i64));
    set.push(kv("error", error));
    set.push(kv("trace", trace.map(str::to_string)));
    Query::new(JOBS).where_eq("id", job.id).update_on(ex, set)?;
    if let Some(b) = job.batch_id {
        ex.execute(BATCH_FAIL, &[SqlValue::Int(b)])?;
        ex.execute(BATCH_DONE, &[SqlValue::Text(now_s), SqlValue::Int(b)])?;
    }
    Ok(())
}

/// Put a failed run back in the queue to run again after `delay_secs`.
pub(crate) fn reschedule(
    ex: &dyn Executor,
    job: &ClaimedJob,
    delay_secs: u64,
    error: &str,
) -> OrmResult<()> {
    let now = now_unix();
    Query::new(JOBS).where_eq("id", job.id).update_on(
        ex,
        vec![
            kv("status", PENDING),
            kv("available_at", iso(now + delay_secs as i64)),
            kv("reserved_at", SqlValue::Null),
            kv("reserve_expires_at", SqlValue::Null),
            kv("error", error),
            kv("updated_at", iso(now)),
        ],
    )?;
    Ok(())
}

/// Jobs stuck in `running` past their reservation (the worker died):
/// retry them, or fail them if they are out of attempts.
pub(crate) fn reap_stale(ex: &dyn Executor, now: i64) -> OrmResult<u64> {
    let stale = Query::new(JOBS)
        .where_eq("status", RUNNING)
        .where_not_null("reserve_expires_at")
        .where_("reserve_expires_at", "<", iso(now))
        .get_on(ex)?;
    let mut n = 0;
    for row in &stale {
        let job = ClaimedJob {
            id: ri(row, "id"),
            queue: rs(row, "queue"),
            name: rs(row, "name"),
            payload: rs(row, "payload"),
            attempts: ri(row, "attempts") as u32,
            max_attempts: ri(row, "max_attempts").max(1) as u32,
            timeout_secs: ri(row, "timeout_secs") as u64,
            batch_id: row.get("batch_id").and_then(|v| v.as_i64()),
            // never succeeds here; the chain stays on the row for a retry
            chain: None,
        };
        let msg = "worker lost: the job's reservation expired";
        if job.attempts >= job.max_attempts {
            mark_failed(ex, &job, msg, None, 0)?;
        } else {
            reschedule(ex, &job, 0, msg)?;
        }
        n += 1;
    }
    Ok(n)
}

// ----------------------------------------------------------------------
// operations (queue:* commands)
// ----------------------------------------------------------------------

pub fn list_failed(ex: &dyn Executor, limit: u64) -> OrmResult<Vec<Row>> {
    Query::new(JOBS)
        .where_eq("status", FAILED)
        .order_by("failed_at", "desc")
        .limit(limit)
        .get_on(ex)
}

/// Requeue a failed job. `reset_attempts` starts it from attempt 1;
/// otherwise its attempts are kept and it gets exactly one more try.
pub fn retry(ex: &dyn Executor, id: i64, reset_attempts: bool) -> OrmResult<()> {
    let row = Query::new(JOBS)
        .where_eq("id", id)
        .where_eq("status", FAILED)
        .first_on(ex)?
        .ok_or_else(|| OrmError::NotFound(format!("no failed job #{id}")))?;
    let attempts = ri(&row, "attempts");
    let max = ri(&row, "max_attempts");
    let (attempts, max) = if reset_attempts {
        (0, max.max(1))
    } else {
        (attempts, max.max(attempts + 1))
    };
    Query::new(JOBS).where_eq("id", id).update_on(
        ex,
        vec![
            kv("status", PENDING),
            kv("attempts", attempts),
            kv("max_attempts", max),
            kv("available_at", iso(now_unix())),
            kv("failed_at", SqlValue::Null),
            kv("finished_at", SqlValue::Null),
            kv("error", SqlValue::Null),
            kv("trace", SqlValue::Null),
            kv("updated_at", iso(now_unix())),
        ],
    )?;
    if let Some(b) = row.get("batch_id").and_then(|v| v.as_i64()) {
        ex.execute(BATCH_REOPEN, &[SqlValue::Int(b)])?;
    }
    Ok(())
}

pub fn retry_all(ex: &dyn Executor, reset_attempts: bool) -> OrmResult<u64> {
    let ids: Vec<i64> = Query::new(JOBS)
        .where_eq("status", FAILED)
        .select(["id"])
        .get_on(ex)?
        .iter()
        .map(|r| ri(r, "id"))
        .collect();
    for id in &ids {
        retry(ex, *id, reset_attempts)?;
    }
    Ok(ids.len() as u64)
}

/// Delete one job, whatever its state.
pub fn forget(ex: &dyn Executor, id: i64) -> OrmResult<bool> {
    Ok(Query::new(JOBS).where_eq("id", id).delete_on(ex)? > 0)
}

/// Delete finished jobs older than `older_than_secs`. `status` is
/// `Some("succeeded")`, `Some("failed")`, or `None` for both.
pub fn purge(ex: &dyn Executor, status: Option<&str>, older_than_secs: u64) -> OrmResult<u64> {
    let cutoff = iso(now_unix() - older_than_secs as i64);
    let q = match status {
        Some(s @ (SUCCEEDED | FAILED)) => Query::new(JOBS).where_eq("status", s),
        None => Query::new(JOBS).where_in("status", [SUCCEEDED, FAILED]),
        Some(other) => {
            return Err(OrmError::Invalid(format!("cannot purge status `{other}`")));
        }
    };
    q.where_not_null("finished_at")
        .where_("finished_at", "<", cutoff)
        .delete_on(ex)
}

/// Delete every *pending* job (of one queue, or of all queues).
pub fn clear(ex: &dyn Executor, queue: Option<&str>) -> OrmResult<u64> {
    let mut q = Query::new(JOBS).where_eq("status", PENDING);
    if let Some(name) = queue {
        q = q.where_eq("queue", name);
    }
    q.delete_on(ex)
}

pub fn set_paused(ex: &dyn Executor, queue: &str, paused: bool) -> OrmResult<()> {
    if Query::new(QUEUES).where_eq("name", queue).exists_on(ex)? {
        Query::new(QUEUES)
            .where_eq("name", queue)
            .update_on(ex, vec![kv("paused", paused)])?;
    } else {
        Query::new(QUEUES).insert_on(ex, vec![kv("name", queue), kv("paused", paused)])?;
    }
    Ok(())
}

/// Counts for one queue.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct QueueStats {
    pub queue: String,
    pub pending: u64,
    pub running: u64,
    pub succeeded: u64,
    pub failed: u64,
    /// Succeeded in the last hour.
    pub succeeded_last_hour: u64,
    pub paused: bool,
}

pub fn status(ex: &dyn Executor) -> OrmResult<Vec<QueueStats>> {
    let mut out: Vec<QueueStats> = Vec::new();
    let slot = |out: &mut Vec<QueueStats>, q: &str| -> usize {
        match out.iter().position(|s| s.queue == q) {
            Some(i) => i,
            None => {
                out.push(QueueStats {
                    queue: q.to_string(),
                    ..Default::default()
                });
                out.len() - 1
            }
        }
    };

    let rows = ex.query(
        "SELECT queue, status, COUNT(*) AS n FROM jobs GROUP BY queue, status",
        &[],
    )?;
    for r in &rows {
        let i = slot(&mut out, &rs(r, "queue"));
        let n = ri(r, "n") as u64;
        match rs(r, "status").as_str() {
            PENDING => out[i].pending = n,
            RUNNING => out[i].running = n,
            SUCCEEDED => out[i].succeeded = n,
            FAILED => out[i].failed = n,
            _ => {}
        }
    }
    let recent = ex.query(
        "SELECT queue, COUNT(*) AS n FROM jobs WHERE status = 'succeeded' AND finished_at >= ? GROUP BY queue",
        &[SqlValue::Text(iso(now_unix() - 3600))],
    )?;
    for r in &recent {
        let i = slot(&mut out, &rs(r, "queue"));
        out[i].succeeded_last_hour = ri(r, "n") as u64;
    }
    for name in paused_queues(ex)? {
        let i = slot(&mut out, &name);
        out[i].paused = true;
    }
    out.sort_by(|a, b| a.queue.cmp(&b.queue));
    Ok(out)
}

#[derive(Debug, Clone)]
pub struct BatchInfo {
    pub id: i64,
    pub name: Option<String>,
    pub total: i64,
    pub pending: i64,
    pub failed: i64,
    pub succeeded: i64,
    pub allow_failures: bool,
    pub created_at: Option<String>,
    pub finished_at: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BatchStatus {
    Running,
    Succeeded,
    Failed,
}

impl BatchInfo {
    /// `Failed` if any job failed — unless `allow_failures` is set.
    pub fn status(&self) -> BatchStatus {
        if self.finished_at.is_none() {
            BatchStatus::Running
        } else if self.failed > 0 && !self.allow_failures {
            BatchStatus::Failed
        } else {
            BatchStatus::Succeeded
        }
    }

    pub(crate) fn from_row(r: &Row) -> Self {
        BatchInfo {
            id: ri(r, "id"),
            name: ro(r, "name"),
            total: ri(r, "total"),
            pending: ri(r, "pending"),
            failed: ri(r, "failed"),
            succeeded: ri(r, "succeeded"),
            allow_failures: rb(r, "allow_failures"),
            created_at: ro(r, "created_at"),
            finished_at: ro(r, "finished_at"),
        }
    }
}

pub fn find_batch(ex: &dyn Executor, id: i64) -> OrmResult<Option<BatchInfo>> {
    Ok(Query::new(BATCHES)
        .where_eq("id", id)
        .first_on(ex)?
        .map(|r| BatchInfo::from_row(&r)))
}
