//! The `queue:*` and `schedule:*` commands.
//!
//! ```ignore
//! // in main():
//! let args: Vec<String> = std::env::args().skip(1).collect();
//! if let Some(result) = fornthulani_plugin_jobs::cli::handle(&args, Some(&schedule::schedule())) {
//!     return result.map_err(|e| std::io::Error::other(e.to_string()));
//! }
//! ```
//!
//! Commands
//!
//! ```text
//! queue:work [--once] [--queues a,b] [--concurrency N]   run the worker (all queues by default)
//! queue:status                 pending / running / failed / succeeded per queue
//! queue:monitor                live status, refreshed every 2 s (Ctrl-C to quit)
//! queue:failed [--limit N]     list failed jobs with their errors
//! queue:retry <id|all> [--reset-attempts]
//! queue:forget <id>            delete one job
//! queue:flush                  purge old finished jobs (ages from [jobs])
//! queue:clear [queue]          delete every pending job (of one queue)
//! queue:pause <queue>          stop workers from taking jobs from it
//! queue:resume <queue>
//! schedule:run                 dispatch the tasks due this minute
//! schedule:list                show the scheduled tasks
//! ```

use crate::config::config;
use crate::schedule::Schedule;
use crate::store;
use crate::util::{ri, rs};
use crate::worker::Worker;
use fornthulani_plugin_orm::{Db, OrmError, OrmResult};
use serde_json::Value;

fn flag_value(args: &[String], name: &str) -> Option<String> {
    for (i, a) in args.iter().enumerate() {
        if a == name {
            return args.get(i + 1).cloned();
        }
        if let Some(v) = a.strip_prefix(&format!("{name}=")) {
            return Some(v.to_string());
        }
    }
    None
}

fn has_flag(args: &[String], name: &str) -> bool {
    args.iter().any(|a| a == name)
}

fn positional(args: &[String]) -> Option<&String> {
    // first argument that is not a flag and not a flag's value
    let mut skip = false;
    for a in args {
        if skip {
            skip = false;
            continue;
        }
        if a.starts_with("--") {
            skip =
                !a.contains('=') && matches!(a.as_str(), "--queues" | "--concurrency" | "--limit");
            continue;
        }
        return Some(a);
    }
    None
}

fn id_arg(args: &[String]) -> OrmResult<i64> {
    positional(args)
        .and_then(|s| s.parse::<i64>().ok())
        .ok_or_else(|| OrmError::Invalid("expected a numeric job id".into()))
}

/// Run a command if `args[0]` is one of ours. Returns `None` for anything
/// else (so you can fall through to your own commands). `schedule` is only
/// needed for the `schedule:*` commands.
pub fn handle(args: &[String], schedule: Option<&Schedule>) -> Option<OrmResult<()>> {
    let cmd = args.first()?.as_str();
    let rest = &args[1..];
    Some(match cmd {
        "queue:work" => work(rest),
        "queue:status" => status(),
        "queue:monitor" => monitor(),
        "queue:failed" => failed(rest),
        "queue:retry" => retry(rest),
        "queue:forget" => forget(rest),
        "queue:flush" => flush(),
        "queue:clear" => clear(rest),
        "queue:pause" => pause(rest, true),
        "queue:resume" => pause(rest, false),
        "schedule:run" => schedule_run(schedule),
        "schedule:list" => schedule_list(schedule),
        _ => return None,
    })
}

fn work(args: &[String]) -> OrmResult<()> {
    let mut w = Worker::new().once(has_flag(args, "--once"));
    if let Some(q) = flag_value(args, "--queues") {
        w = w.queues(
            q.split(',')
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty()),
        );
    }
    if let Some(n) = flag_value(args, "--concurrency") {
        let n: usize = n
            .parse()
            .map_err(|_| OrmError::Invalid("--concurrency expects a number".into()))?;
        w = w.concurrency(n);
    }
    let once = has_flag(args, "--once");
    if !once {
        println!(
            "[jobs] worker started (jobs: {}). Ctrl-C to stop.",
            crate::job::registered().join(", ")
        );
    }
    let stats = w.run()?;
    if once {
        println!(
            "processed {} (succeeded {}, retried {}, failed {})",
            stats.processed, stats.succeeded, stats.retried, stats.failed
        );
    }
    Ok(())
}

fn print_status() -> OrmResult<()> {
    let conn = Db::get()?;
    let rows = store::status(conn.as_executor())?;
    if rows.is_empty() {
        println!("no jobs");
        return Ok(());
    }
    println!(
        "{:<20} {:>8} {:>8} {:>10} {:>8} {:>10}  ",
        "queue", "pending", "running", "succeeded", "failed", "done/hour"
    );
    for r in rows {
        println!(
            "{:<20} {:>8} {:>8} {:>10} {:>8} {:>10}  {}",
            r.queue,
            r.pending,
            r.running,
            r.succeeded,
            r.failed,
            r.succeeded_last_hour,
            if r.paused { "PAUSED" } else { "" }
        );
    }
    Ok(())
}

fn status() -> OrmResult<()> {
    print_status()
}

fn monitor() -> OrmResult<()> {
    loop {
        // clear screen + home
        print!("\x1b[2J\x1b[H");
        println!(
            "fornthulani jobs — {} UTC\n",
            crate::util::iso(crate::util::now_unix())
        );
        print_status()?;
        std::thread::sleep(std::time::Duration::from_secs(2));
    }
}

fn failed(args: &[String]) -> OrmResult<()> {
    let limit = flag_value(args, "--limit")
        .and_then(|s| s.parse().ok())
        .unwrap_or(50u64);
    let conn = Db::get()?;
    let rows = store::list_failed(conn.as_executor(), limit)?;
    if rows.is_empty() {
        println!("no failed jobs");
    }
    for r in rows {
        let error = r.get("error").and_then(Value::as_str).unwrap_or("");
        println!(
            "#{:<6} {:<28} queue={:<12} attempts={}/{}  failed_at={}\n        {}",
            ri(&r, "id"),
            rs(&r, "name"),
            rs(&r, "queue"),
            ri(&r, "attempts"),
            ri(&r, "max_attempts"),
            rs(&r, "failed_at"),
            error.lines().next().unwrap_or("")
        );
    }
    Ok(())
}

fn retry(args: &[String]) -> OrmResult<()> {
    let reset = has_flag(args, "--reset-attempts");
    let conn = Db::get()?;
    if positional(args).map(String::as_str) == Some("all") {
        let n = store::retry_all(conn.as_executor(), reset)?;
        println!("requeued {n} failed job(s)");
    } else {
        let id = id_arg(args)?;
        store::retry(conn.as_executor(), id, reset)?;
        println!("requeued job #{id}");
    }
    Ok(())
}

fn forget(args: &[String]) -> OrmResult<()> {
    let id = id_arg(args)?;
    let conn = Db::get()?;
    if store::forget(conn.as_executor(), id)? {
        println!("deleted job #{id}");
        Ok(())
    } else {
        Err(OrmError::NotFound(format!("no job #{id}")))
    }
}

fn flush() -> OrmResult<()> {
    let cfg = config();
    let conn = Db::get()?;
    let ex = conn.as_executor();
    let a = store::purge(ex, Some(store::SUCCEEDED), cfg.purge_succeeded_after_secs)?;
    let b = store::purge(ex, Some(store::FAILED), cfg.purge_failed_after_secs)?;
    println!("purged {a} succeeded and {b} failed job(s)");
    Ok(())
}

fn clear(args: &[String]) -> OrmResult<()> {
    let conn = Db::get()?;
    let queue = positional(args).map(String::as_str);
    let n = store::clear(conn.as_executor(), queue)?;
    println!("deleted {n} pending job(s)");
    Ok(())
}

fn pause(args: &[String], paused: bool) -> OrmResult<()> {
    let queue =
        positional(args).ok_or_else(|| OrmError::Invalid("expected a queue name".into()))?;
    let conn = Db::get()?;
    store::set_paused(conn.as_executor(), queue, paused)?;
    println!(
        "queue `{queue}` {}",
        if paused { "paused" } else { "resumed" }
    );
    Ok(())
}

fn schedule_run(schedule: Option<&Schedule>) -> OrmResult<()> {
    let s = schedule.ok_or_else(|| OrmError::Invalid("no schedule defined".into()))?;
    let fired = s.run()?;
    if fired.is_empty() {
        println!("nothing due");
    } else {
        println!("dispatched: {}", fired.join(", "));
    }
    Ok(())
}

fn schedule_list(schedule: Option<&Schedule>) -> OrmResult<()> {
    let s = schedule.ok_or_else(|| OrmError::Invalid("no schedule defined".into()))?;
    for (name, expr) in s.describe() {
        println!("{name:<28} {expr}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(a: &[&str]) -> Vec<String> {
        a.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn flag_parsing() {
        let a = v(&["--once", "--queues", "high,low", "--concurrency=2"]);
        assert!(has_flag(&a, "--once"));
        assert_eq!(flag_value(&a, "--queues").as_deref(), Some("high,low"));
        assert_eq!(flag_value(&a, "--concurrency").as_deref(), Some("2"));
        assert_eq!(flag_value(&a, "--limit"), None);
    }

    #[test]
    fn positional_skips_flag_values() {
        assert_eq!(
            positional(&v(&["--limit", "5", "42"])).map(String::as_str),
            Some("42")
        );
        assert_eq!(
            positional(&v(&["all", "--reset-attempts"])).map(String::as_str),
            Some("all")
        );
        assert_eq!(positional(&v(&["--reset-attempts"])), None);
        assert!(id_arg(&v(&["abc"])).is_err());
        assert_eq!(id_arg(&v(&["7"])).unwrap(), 7);
    }

    #[test]
    fn unknown_commands_fall_through() {
        assert!(handle(&v(&["serve"]), None).is_none());
        assert!(handle(&[], None).is_none());
    }
}
