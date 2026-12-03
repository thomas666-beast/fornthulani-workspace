//! The jobs test suite, shared by every database. One function: the
//! connection and the job registry are process-wide.
#![allow(dead_code)]

use fornthulani_plugin_jobs::{
    self as jobs, Backoff, Batch, BatchStatus, Chain, Job, JobContext, JobError, JobsConfig,
    Schedule, Worker,
};
use fornthulani_plugin_orm::{Connection, Db, Migrator, OrmError, OrmResult, Query, Row, SqlValue};
use serde::{Deserialize, Serialize};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// ISO-8601 UTC text. The jobs plugin has this internally; the tests need
/// their own copy because `fornthulani_plugin_orm::iso_from_unix` no longer
/// exists in the current ORM.
fn iso(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = if m <= 2 { y + 1 } else { y };
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

fn ri(row: &Row, k: &str) -> i64 {
    row.get(k).and_then(serde_json::Value::as_i64).unwrap_or(0)
}

static LOG: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn log(s: impl Into<String>) {
    LOG.lock().unwrap().push(s.into());
}

fn take_log() -> Vec<String> {
    std::mem::take(&mut *LOG.lock().unwrap())
}

// ---------------------------------------------------------------- jobs

#[derive(Serialize, Deserialize)]
struct Echo {
    tag: String,
}

impl Job for Echo {
    const NAME: &'static str = "echo";

    fn run(&self, _: &JobContext<'_>) -> Result<(), JobError> {
        log(format!("echo:{}", self.tag));
        Ok(())
    }
}

#[derive(Serialize, Deserialize)]
struct Flaky {
    fail_times: u32,
}

impl Job for Flaky {
    const NAME: &'static str = "flaky";
    const MAX_ATTEMPTS: u32 = 3;

    fn backoff() -> Backoff {
        Backoff::custom(|_| 0) // retry immediately so the test is fast
    }

    fn run(&self, ctx: &JobContext<'_>) -> Result<(), JobError> {
        if ctx.attempt <= self.fail_times {
            Err(JobError::retry(format!("flaky attempt {}", ctx.attempt)))
        } else {
            Ok(())
        }
    }
}

#[derive(Serialize, Deserialize)]
struct Perm;

impl Job for Perm {
    const NAME: &'static str = "perm";

    fn run(&self, _: &JobContext<'_>) -> Result<(), JobError> {
        Err(JobError::permanent("never going to work"))
    }
}

#[derive(Serialize, Deserialize)]
struct Boom;

impl Job for Boom {
    const NAME: &'static str = "boom";
    const MAX_ATTEMPTS: u32 = 1;

    fn run(&self, _: &JobContext<'_>) -> Result<(), JobError> {
        panic!("kaboom");
    }
}

#[derive(Serialize, Deserialize)]
struct Slow {
    ms: u64,
}

impl Job for Slow {
    const NAME: &'static str = "slow";
    const MAX_ATTEMPTS: u32 = 1;
    const TIMEOUT_SECS: u64 = 1;

    fn run(&self, ctx: &JobContext<'_>) -> Result<(), JobError> {
        let end = Instant::now() + Duration::from_millis(self.ms);
        while Instant::now() < end && !ctx.is_cancelled() {
            std::thread::sleep(Duration::from_millis(25));
        }
        Ok(())
    }
}

#[derive(Serialize, Deserialize)]
struct Uniq {
    id: i64,
    v: String,
}

impl Job for Uniq {
    const NAME: &'static str = "uniq";

    fn unique_key(&self) -> Option<String> {
        Some(format!("u{}", self.id))
    }

    fn run(&self, _: &JobContext<'_>) -> Result<(), JobError> {
        log(format!("uniq:{}:{}", self.id, self.v));
        Ok(())
    }
}

#[derive(Serialize, Deserialize)]
struct Note {
    body: String,
    fail: bool,
}

impl Job for Note {
    const NAME: &'static str = "note";
    const TRANSACTION: bool = true;

    fn run(&self, ctx: &JobContext<'_>) -> Result<(), JobError> {
        Query::new("notes")
            .insert_on(ctx.db(), vec![("body".into(), self.body.as_str().into())])?;

        if self.fail {
            return Err(JobError::permanent("rolled back please"));
        }

        Ok(())
    }
}

#[derive(Serialize, Deserialize)]
struct Hooked {
    tag: String,
    fail: bool,
}

impl Job for Hooked {
    const NAME: &'static str = "hooked";
    const MAX_ATTEMPTS: u32 = 2;

    fn backoff() -> Backoff {
        Backoff::custom(|_| 0)
    }

    fn before_run(&self, _: &JobContext<'_>) {
        log(format!("before:{}", self.tag));
    }

    fn after_run(&self, _: &JobContext<'_>) {
        log(format!("after:{}", self.tag));
    }

    fn on_retry(&self, attempt: u32, _: &JobContext<'_>) {
        log(format!("retry:{}:{attempt}", self.tag));
    }

    fn on_failure(&self, _: &JobError, _: &JobContext<'_>) {
        log(format!("failure:{}", self.tag));
    }

    fn run(&self, _: &JobContext<'_>) -> Result<(), JobError> {
        if self.fail {
            Err(JobError::retry("hooked failure"))
        } else {
            Ok(())
        }
    }
}

struct AppCfg {
    greeting: &'static str,
}

#[derive(Serialize, Deserialize)]
struct UsesCfg;

impl Job for UsesCfg {
    const NAME: &'static str = "uses_cfg";

    fn run(&self, ctx: &JobContext<'_>) -> Result<(), JobError> {
        let cfg = ctx
            .app_config::<AppCfg>()
            .ok_or_else(|| JobError::permanent("no app config"))?;

        log(format!("cfg:{}", cfg.greeting));
        Ok(())
    }
}

// ---------------------------------------------------------------- helpers

fn row(id: i64) -> Row {
    Db::table("jobs")
        .where_eq("id", id)
        .first()
        .unwrap()
        .unwrap()
}

fn status_of(id: i64) -> String {
    row(id)["status"].as_str().unwrap().to_string()
}

fn pending(name: &str) -> u64 {
    Db::table("jobs")
        .where_eq("name", name)
        .where_eq("status", "pending")
        .count()
        .unwrap()
}

fn once() -> jobs::WorkerStats {
    Worker::new().once(true).run().unwrap()
}

fn once_on(queues: &[&str]) -> jobs::WorkerStats {
    Worker::new()
        .once(true)
        .queues(queues.iter().map(|s| s.to_string()))
        .run()
        .unwrap()
}

fn echo(tag: &str) -> Echo {
    Echo { tag: tag.into() }
}

fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64
}

// ---------------------------------------------------------------- the suite

pub fn run(conn: impl Connection + 'static) {
    conn.as_executor()
        .execute_batch(
            "DROP TABLE IF EXISTS notes; DROP TABLE IF EXISTS job_queues; \
             DROP TABLE IF EXISTS job_batches; DROP TABLE IF EXISTS jobs; \
             DROP TABLE IF EXISTS _migrations; \
             CREATE TABLE notes (id INTEGER, body TEXT)",
        )
        .unwrap();

    Migrator::new(jobs::migrations()).run(&conn).unwrap();
    Db::set(conn);

    jobs::configure(JobsConfig {
        max_concurrency: 2,
        poll_interval_ms: 10,
        batch_size: 100,
        ..JobsConfig::default()
    });

    jobs::register::<Echo>();
    jobs::register::<Flaky>();
    jobs::register::<Perm>();
    jobs::register::<Boom>();
    jobs::register::<Slow>();
    jobs::register::<Uniq>();
    jobs::register::<Note>();
    jobs::register::<Hooked>();
    jobs::register::<UsesCfg>();
    jobs::set_app_config(AppCfg { greeting: "hi" });

    static BEFORE: AtomicUsize = AtomicUsize::new(0);
    static AFTER: AtomicUsize = AtomicUsize::new(0);
    static OK_EVENTS: AtomicUsize = AtomicUsize::new(0);
    static FAIL_EVENTS: AtomicUsize = AtomicUsize::new(0);

    jobs::before_dispatch(|_| {
        BEFORE.fetch_add(1, Ordering::SeqCst);
    });

    jobs::after_dispatch(|e| {
        assert!(e.job_id > 0);
        AFTER.fetch_add(1, Ordering::SeqCst);
    });

    jobs::on_success(|_| {
        OK_EVENTS.fetch_add(1, Ordering::SeqCst);
    });

    jobs::on_failure(|e| {
        assert!(e.error.is_some());
        FAIL_EVENTS.fetch_add(1, Ordering::SeqCst);
    });

    // ---- dispatch + run + app config
    let id = echo("a").dispatch().unwrap();
    assert!(id > 0);
    assert_eq!(status_of(id), "pending");

    UsesCfg.dispatch().unwrap();

    let s = once();
    assert_eq!((s.processed, s.succeeded, s.failed), (2, 2, 0));

    let l = take_log();
    assert!(
        l.contains(&"echo:a".to_string()) && l.contains(&"cfg:hi".to_string()),
        "{l:?}"
    );

    assert_eq!(status_of(id), "succeeded");
    assert!(row(id)["duration_ms"].as_i64().is_some());
    assert_eq!(BEFORE.load(Ordering::SeqCst), AFTER.load(Ordering::SeqCst));
    assert_eq!(OK_EVENTS.load(Ordering::SeqCst), 2);

    // ---- retries with backoff, then success
    let id = Flaky { fail_times: 2 }.dispatch().unwrap();

    let s = once();
    assert_eq!((s.retried, s.succeeded), (2, 1), "{s:?}");

    let r = row(id);
    assert_eq!(
        (
            r["status"].as_str().unwrap(),
            r["attempts"].as_i64().unwrap()
        ),
        ("succeeded", 3)
    );

    // ---- retries exhausted -> failed, error kept; manual retry
    let id = Flaky { fail_times: 99 }.dispatch().unwrap();

    let s = once();
    assert_eq!((s.retried, s.failed), (2, 1));

    let r = row(id);
    assert_eq!(r["status"], "failed");
    assert_eq!(r["attempts"], 3);
    assert!(r["error"].as_str().unwrap().contains("flaky attempt 3"));
    assert!(r["failed_at"].as_str().is_some());
    assert!(
        !jobs::list_failed(Db::get().unwrap().as_executor(), 10)
            .unwrap()
            .is_empty()
    );

    FAIL_EVENTS.store(0, Ordering::SeqCst);

    let ex = Db::get().unwrap();
    jobs::retry(ex.as_executor(), id, false).unwrap(); // keep attempts

    let r = row(id);
    assert_eq!(
        (
            r["status"].as_str().unwrap(),
            r["attempts"].as_i64().unwrap(),
            r["max_attempts"].as_i64().unwrap()
        ),
        ("pending", 3, 4)
    );

    let s = once();
    assert_eq!(s.failed, 1, "exactly one more try");
    assert_eq!(row(id)["attempts"], 4);

    jobs::retry(ex.as_executor(), id, true).unwrap(); // reset attempts

    let r = row(id);
    assert_eq!(
        (
            r["status"].as_str().unwrap(),
            r["attempts"].as_i64().unwrap()
        ),
        ("pending", 0)
    );

    assert!(jobs::retry(ex.as_executor(), 987_654, false).is_err());
    assert!(jobs::forget(ex.as_executor(), id).unwrap());
    assert!(!jobs::forget(ex.as_executor(), id).unwrap());

    // ---- permanent failure: no retry
    let id = Perm.dispatch().unwrap();

    let s = once();
    assert_eq!((s.retried, s.failed), (0, 1));
    assert_eq!(row(id)["attempts"], 1);

    assert!(jobs::retry_all(ex.as_executor(), true).unwrap() >= 1);

    Db::table("jobs")
        .where_eq("status", "pending")
        .delete()
        .unwrap();

    // ---- a panic is a failure, with a trace; the worker survives
    let id = Boom.dispatch().unwrap();
    echo("after-panic").dispatch().unwrap();

    let s = once();
    assert_eq!((s.failed, s.succeeded), (1, 1));

    let r = row(id);
    assert!(r["error"].as_str().unwrap().contains("kaboom"));
    assert!(
        r["trace"].as_str().map(|t| !t.is_empty()).unwrap_or(false),
        "trace stored"
    );

    take_log();

    // ---- timeout is enforced
    let id = Slow { ms: 4000 }.dispatch().unwrap();
    let t = Instant::now();

    let s = once();
    assert!(
        t.elapsed() < Duration::from_secs(3),
        "worker must not wait for the slow job"
    );
    assert_eq!(s.failed, 1);
    assert!(row(id)["error"].as_str().unwrap().contains("timed out"));

    // ---- delay / at
    let id = echo("later").pending().delay(3600).dispatch().unwrap();
    assert_eq!(once().processed, 0, "delayed job is not ready");

    let past = echo("past").pending().at(now() - 10).dispatch().unwrap();
    assert_eq!(once().processed, 1);
    assert_eq!(status_of(past), "succeeded");
    assert_eq!(status_of(id), "pending");

    jobs::forget(ex.as_executor(), id).unwrap();
    take_log();

    // ---- priority (lower first) and queue order
    echo("low").pending().priority(5).dispatch().unwrap();
    echo("high").pending().priority(1).dispatch().unwrap();
    echo("mid").pending().priority(3).dispatch().unwrap();

    Worker::new().once(true).concurrency(1).run().unwrap();
    assert_eq!(take_log(), ["echo:high", "echo:mid", "echo:low"]);

    echo("on-b").pending().on_queue("b").dispatch().unwrap();
    echo("on-a").pending().on_queue("a").dispatch().unwrap();

    Worker::new()
        .once(true)
        .concurrency(1)
        .queues(["a", "b"])
        .run()
        .unwrap();

    assert_eq!(
        take_log(),
        ["echo:on-a", "echo:on-b"],
        "queues are served in the given order"
    );

    // ---- named queue is ignored by a worker for another queue
    echo("mail").pending().on_queue("mail").dispatch().unwrap();
    assert_eq!(once_on(&["default"]).processed, 0);
    assert_eq!(once_on(&["mail"]).processed, 1);
    take_log();

    // ---- the default worker serves every queue that is not paused
    echo("any-mail")
        .pending()
        .on_queue("mail")
        .dispatch()
        .unwrap();
    echo("any-sms")
        .pending()
        .on_queue("sms")
        .dispatch()
        .unwrap();
    jobs::set_paused(ex.as_executor(), "sms", true).unwrap();
    assert_eq!(once().processed, 1);
    assert_eq!(take_log(), ["echo:any-mail"]);
    jobs::set_paused(ex.as_executor(), "sms", false).unwrap();
    assert_eq!(once_on(&["critical", jobs::ANY_QUEUE]).processed, 1);
    assert_eq!(take_log(), ["echo:any-sms"]);

    // ---- unique keys
    let a = Uniq {
        id: 1,
        v: "first".into(),
    }
    .dispatch()
    .unwrap();

    let b = Uniq {
        id: 1,
        v: "second".into(),
    }
    .dispatch()
    .unwrap();

    assert_eq!(a, b, "duplicate dispatch returns the existing id");
    assert_eq!(pending("uniq"), 1);

    let c = Uniq {
        id: 1,
        v: "third".into(),
    }
    .pending()
    .unique_replace()
    .dispatch()
    .unwrap();

    assert_eq!(a, c);

    once();
    assert_eq!(
        take_log(),
        ["uniq:1:third"],
        "replace overwrote the pending payload"
    );

    let d = Uniq {
        id: 1,
        v: "again".into(),
    }
    .dispatch()
    .unwrap();

    assert_ne!(a, d, "the key is released when the job completes");

    once();
    take_log();

    // per-queue vs global
    let g1 = echo("g").pending().unique("same").dispatch().unwrap();

    let g2 = echo("g")
        .pending()
        .unique("same")
        .on_queue("other")
        .dispatch()
        .unwrap();

    assert_eq!(g1, g2, "global uniqueness spans queues");

    let p1 = echo("p")
        .pending()
        .unique("pk")
        .unique_per_queue()
        .dispatch()
        .unwrap();

    let p2 = echo("p")
        .pending()
        .unique("pk")
        .unique_per_queue()
        .on_queue("other")
        .dispatch()
        .unwrap();

    assert_ne!(p1, p2, "per-queue uniqueness does not");

    Db::table("jobs")
        .where_eq("status", "pending")
        .delete()
        .unwrap();

    // dedupe window
    let w1 = echo("w")
        .pending()
        .unique("win")
        .unique_for(1)
        .dispatch()
        .unwrap();

    assert_eq!(
        w1,
        echo("w")
            .pending()
            .unique("win")
            .unique_for(1)
            .dispatch()
            .unwrap()
    );

    std::thread::sleep(Duration::from_millis(2100));

    let w2 = echo("w")
        .pending()
        .unique("win")
        .unique_for(1)
        .dispatch()
        .unwrap();

    assert_ne!(w1, w2, "the window elapsed: the key is free again");

    Db::table("jobs")
        .where_eq("status", "pending")
        .delete()
        .unwrap();

    // ---- batches
    let ok_batch = Batch::new()
        .named("ok")
        .add_job(echo("b1"))
        .add_job(echo("b2"))
        .dispatch()
        .unwrap();

    let bad_batch = Batch::new()
        .add_job(echo("b3"))
        .add_job(Perm)
        .dispatch()
        .unwrap();

    let lenient = Batch::new()
        .allow_failures(true)
        .add_job(echo("b4"))
        .add_job(Perm)
        .dispatch()
        .unwrap();

    assert_eq!(
        Batch::find(ok_batch).unwrap().unwrap().status(),
        BatchStatus::Running
    );
    assert_eq!(Batch::find(ok_batch).unwrap().unwrap().total, 2);

    once();

    let i = Batch::find(ok_batch).unwrap().unwrap();
    assert_eq!((i.total, i.pending, i.succeeded, i.failed), (2, 0, 2, 0));
    assert!(i.finished_at.is_some());
    assert_eq!(i.status(), BatchStatus::Succeeded);

    let i = Batch::find(bad_batch).unwrap().unwrap();
    assert_eq!((i.succeeded, i.failed), (1, 1));
    assert_eq!(
        i.status(),
        BatchStatus::Failed,
        "any failure fails the batch"
    );

    assert_eq!(
        Batch::find(lenient).unwrap().unwrap().status(),
        BatchStatus::Succeeded
    );

    assert!(Batch::new().dispatch().is_err(), "empty batch");
    take_log();

    // ---- chains: in order, stop on failure, delays count from the previous job
    take_log();
    let first = Chain::new()
        .then(echo("c1"))
        .then(echo("c2"))
        .then(echo("c3"))
        .dispatch()
        .unwrap();
    assert!(row(first)["chain"].as_str().unwrap().contains("c2"));
    for _ in 0..4 {
        once();
    }
    let ran: Vec<String> = take_log()
        .into_iter()
        .filter(|l| l.starts_with("echo:c"))
        .collect();
    assert_eq!(
        ran,
        ["echo:c1", "echo:c2", "echo:c3"],
        "chain runs in order"
    );

    let broken = Chain::new()
        .then(echo("c4"))
        .then(Perm)
        .then(echo("c5"))
        .dispatch()
        .unwrap();
    for _ in 0..4 {
        once();
    }
    let log = take_log();
    assert!(log.contains(&"echo:c4".to_string()));
    assert!(
        !log.contains(&"echo:c5".to_string()),
        "a failure stops the chain"
    );
    assert_eq!(status_of(broken), "succeeded");
    let failed = Db::table("jobs")
        .where_eq("name", "perm")
        .where_eq("status", "failed")
        .order_by("id", "desc")
        .first()
        .unwrap()
        .unwrap();
    assert!(
        failed["chain"].as_str().unwrap_or("").contains("c5"),
        "the rest is kept for queue:retry"
    );

    Chain::new()
        .then(echo("d1"))
        .then_pending(echo("d2").pending().delay(3600))
        .dispatch()
        .unwrap();
    once();
    let d2 = Db::table("jobs")
        .where_eq("status", "pending")
        .where_eq("name", "echo")
        .order_by("id", "desc")
        .first()
        .unwrap()
        .unwrap();
    assert!(d2["payload"].as_str().unwrap().contains("d2"));
    assert!(d2["available_at"].as_str().unwrap() > iso(now() + 3000).as_str());
    jobs::forget(Db::get().unwrap().as_executor(), ri(&d2, "id")).unwrap();
    assert!(Chain::new().dispatch().is_err(), "empty chain");
    take_log();

    // ---- dispatching inside a transaction
    let before = Db::table("jobs").count().unwrap();

    let r: OrmResult<()> = Db::transaction(|tx| {
        echo("rolled-back").dispatch_on(tx)?;
        Err(OrmError::Invalid("abort".into()))
    });

    assert!(r.is_err());
    assert_eq!(
        Db::table("jobs").count().unwrap(),
        before,
        "no job survives a rollback"
    );

    let id = Db::transaction(|tx| echo("committed").dispatch_on(tx)).unwrap();
    assert_eq!(status_of(id), "pending");

    once();
    take_log();

    // ---- jobs that run in a transaction
    Note {
        body: "kept".into(),
        fail: false,
    }
    .dispatch()
    .unwrap();

    Note {
        body: "discarded".into(),
        fail: true,
    }
    .dispatch()
    .unwrap();

    once();

    let bodies: Vec<String> = Db::table("notes")
        .get()
        .unwrap()
        .iter()
        .map(|r| r["body"].as_str().unwrap().to_string())
        .collect();

    assert_eq!(
        bodies,
        ["kept"],
        "the failing job's writes were rolled back"
    );

    // ---- per-job hooks and global listeners
    Hooked {
        tag: "ok".into(),
        fail: false,
    }
    .dispatch()
    .unwrap();

    once();
    assert_eq!(take_log(), ["before:ok", "after:ok"]);

    FAIL_EVENTS.store(0, Ordering::SeqCst);

    Hooked {
        tag: "bad".into(),
        fail: true,
    }
    .dispatch()
    .unwrap();

    once();

    assert_eq!(
        take_log(),
        ["before:bad", "retry:bad:1", "before:bad", "failure:bad"]
    );

    assert_eq!(
        FAIL_EVENTS.load(Ordering::SeqCst),
        1,
        "global on_failure fires once, at the end"
    );

    // ---- pause / resume
    jobs::set_paused(ex.as_executor(), "slowlane", true).unwrap();
    echo("p").pending().on_queue("slowlane").dispatch().unwrap();
    assert_eq!(once_on(&["slowlane"]).processed, 0);

    let st = jobs::status(ex.as_executor()).unwrap();
    assert!(
        st.iter()
            .any(|q| q.queue == "slowlane" && q.paused && q.pending == 1)
    );

    jobs::set_paused(ex.as_executor(), "slowlane", false).unwrap();
    assert_eq!(once_on(&["slowlane"]).processed, 1);
    take_log();

    // ---- recovery of a job whose worker died
    let id = echo("zombie").dispatch().unwrap();

    Query::new("jobs")
        .where_eq("id", id)
        .update_on(
            ex.as_executor(),
            vec![
                ("status".into(), "running".into()),
                ("attempts".into(), SqlValue::Int(1)),
                ("reserve_expires_at".into(), iso(now() - 100).into()),
            ],
        )
        .unwrap();

    once();
    assert_eq!(status_of(id), "succeeded", "a lost job is retried");
    take_log();

    // ---- a job nobody registered is retried later, not lost or crashed on
    let ghost_row = Query::new("jobs")
        .insert_returning_on(
            ex.as_executor(),
            vec![
                ("queue".into(), "default".into()),
                ("name".into(), "ghost".into()),
                ("payload".into(), "{}".into()),
                ("available_at".into(), iso(now() - 1).into()),
            ],
        )
        .unwrap();

    let ghost = ri(&ghost_row, "id");

    once();

    let r = row(ghost);
    assert_eq!(r["status"], "pending");
    assert!(
        r["error"]
            .as_str()
            .unwrap()
            .contains("no handler registered")
    );

    jobs::forget(ex.as_executor(), ghost).unwrap();

    // ---- scheduler
    let sched = Schedule::new()
        .job("tick", "* * * * *", || echo("scheduled"))
        .job("never", "0 0 31 2 *", || echo("never"));

    sched.validate().unwrap();

    let at = now();
    assert_eq!(sched.run_at(at).unwrap(), ["tick"]);
    assert_eq!(
        sched.run_at(at).unwrap(),
        ["tick"],
        "fires, but is de-duplicated"
    );

    once();
    assert_eq!(
        take_log(),
        ["echo:scheduled"],
        "one run per minute however often schedule:run runs"
    );

    jobs::configure(JobsConfig {
        max_concurrency: 2,
        poll_interval_ms: 10,
        batch_size: 100,
        schedule_disabled: vec!["tick".into()],
        ..JobsConfig::default()
    });

    assert!(
        sched.run_at(at + 3600).unwrap().is_empty(),
        "disabled task is skipped"
    );

    assert!(
        Schedule::new()
            .job("bad", "nonsense", || echo("x"))
            .validate()
            .is_err()
    );

    // ---- housekeeping
    std::thread::sleep(Duration::from_millis(1100));

    assert!(jobs::purge(ex.as_executor(), Some("succeeded"), 0).unwrap() > 0);
    assert_eq!(
        jobs::purge(ex.as_executor(), Some("failed"), 100_000).unwrap(),
        0
    );
    assert!(jobs::purge(ex.as_executor(), Some("pending"), 0).is_err());

    echo("x").pending().on_queue("junk").dispatch().unwrap();
    assert_eq!(jobs::clear(ex.as_executor(), Some("junk")).unwrap(), 1);
    assert!(!jobs::registered().is_empty());
}
