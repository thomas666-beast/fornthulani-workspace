//! Scheduled tasks: declare them in code, run `schedule:run` every minute
//! (from cron or a systemd timer) and each due task is dispatched as a job.
//!
//! ```ignore
//! // src/schedule.rs
//! pub fn schedule() -> Schedule {
//!     Schedule::new()
//!         .job("cleanup", "every 10 minutes", || CleanupJob {})
//!         .job("report", "0 8 * * 1-5", || DailyReport {})   // 08:00 UTC on weekdays
//!             .only_in(&["production"])
//! }
//! ```
//!
//! Expressions (UTC): five-field cron (`*`, `*/n`, `a`, `a,b`, `a-b`,
//! `a-b/n`; day-of-week 0-6 with 0 = Sunday), `every N minutes|hours|days`,
//! `every minute|hour|day`, `hourly`, `daily`.
//!
//! Safe to run on several machines: each task dispatch carries the unique
//! key `schedule:<name>:<minute>`, so a minute fires once however many
//! `schedule:run` processes see it.
//!
//! Operations: `[jobs] schedule_enabled`, `schedule_disabled = ["name"]`,
//! `JOBS_SCHEDULE_ENABLED`, `JOBS_SCHEDULE_DISABLED=a,b`, and the
//! per-task override `JOBS_SCHEDULE_<NAME>="every 5 minutes"`
//! (name upper-cased, other characters as `_`).

use crate::config::config;
use crate::dispatch::{NewJob, PendingDispatch, UniqueSpec, dispatch_new};
use crate::job::{Job, UniqueMode};
use fornthulani_plugin_orm::{Db, OrmError, OrmResult};

// ----------------------------------------------------------------------
// time
// ----------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Moment {
    unix: i64,
    minute: u32,
    hour: u32,
    day: u32,
    month: u32,
    /// 0 = Sunday
    weekday: u32,
}

pub(crate) fn moment(unix: i64) -> Moment {
    let days = unix.div_euclid(86_400);
    let rem = unix.rem_euclid(86_400);
    // civil-from-days (Howard Hinnant)
    let z = days + 719_468;
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    Moment {
        unix,
        minute: ((rem % 3600) / 60) as u32,
        hour: (rem / 3600) as u32,
        day,
        month,
        weekday: (days + 4).rem_euclid(7) as u32, // 1970-01-01 was a Thursday
    }
}

// ----------------------------------------------------------------------
// expressions
// ----------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Expr {
    Cron(Cron),
    EveryMinutes(u32),
    EveryHours(u32),
    EveryDays(u32),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Cron {
    minutes: [bool; 60],
    hours: [bool; 24],
    days: [bool; 32],
    months: [bool; 13],
    weekdays: [bool; 7],
    day_restricted: bool,
    weekday_restricted: bool,
}

/// Parse one cron field into a membership table over `min..=max`.
fn field(spec: &str, min: u32, max: u32, out: &mut [bool]) -> Result<bool, String> {
    let mut restricted = false;
    for part in spec.split(',') {
        let (range, step) = match part.split_once('/') {
            Some((r, s)) => (
                r,
                s.parse::<u32>()
                    .ok()
                    .filter(|n| *n > 0)
                    .ok_or_else(|| format!("bad step in `{part}`"))?,
            ),
            None => (part, 1),
        };
        let (lo, hi) = if range == "*" {
            (min, max)
        } else if let Some((a, b)) = range.split_once('-') {
            (
                a.parse::<u32>()
                    .map_err(|_| format!("bad number in `{part}`"))?,
                b.parse::<u32>()
                    .map_err(|_| format!("bad number in `{part}`"))?,
            )
        } else {
            let n = range
                .parse::<u32>()
                .map_err(|_| format!("bad number in `{part}`"))?;
            // `5/10` means "from 5 on, every 10"
            if part.contains('/') { (n, max) } else { (n, n) }
        };
        if lo < min || hi > max || lo > hi {
            return Err(format!("`{part}` is outside {min}-{max}"));
        }
        if range != "*" || step != 1 {
            restricted = true;
        }
        let mut v = lo;
        while v <= hi {
            out[v as usize] = true;
            v += step;
        }
    }
    Ok(restricted)
}

impl Expr {
    pub(crate) fn parse(s: &str) -> Result<Expr, String> {
        let s = s.trim();
        let lower = s.to_ascii_lowercase();
        match lower.as_str() {
            "hourly" => return Ok(Expr::EveryHours(1)),
            "daily" => return Ok(Expr::EveryDays(1)),
            _ => {}
        }
        if let Some(rest) = lower.strip_prefix("every ") {
            let words: Vec<&str> = rest.split_whitespace().collect();
            let (n, unit) = match words.as_slice() {
                [unit] => (1u32, *unit),
                [n, unit] => (
                    n.parse::<u32>()
                        .ok()
                        .filter(|n| *n > 0)
                        .ok_or_else(|| format!("bad interval `{s}`"))?,
                    *unit,
                ),
                _ => return Err(format!("cannot parse `{s}`")),
            };
            return match unit {
                "minute" | "minutes" => Ok(Expr::EveryMinutes(n)),
                "hour" | "hours" => Ok(Expr::EveryHours(n)),
                "day" | "days" => Ok(Expr::EveryDays(n)),
                "second" | "seconds" => Err(
                    "the scheduler runs once a minute: intervals below a minute are not possible"
                        .into(),
                ),
                _ => Err(format!("unknown unit in `{s}` (minutes, hours, days)")),
            };
        }

        let f: Vec<&str> = s.split_whitespace().collect();
        if f.len() != 5 {
            return Err(format!(
                "`{s}` is neither `every N minutes|hours|days` nor a 5-field cron expression"
            ));
        }
        let mut c = Cron {
            minutes: [false; 60],
            hours: [false; 24],
            days: [false; 32],
            months: [false; 13],
            weekdays: [false; 7],
            day_restricted: false,
            weekday_restricted: false,
        };
        field(f[0], 0, 59, &mut c.minutes)?;
        field(f[1], 0, 23, &mut c.hours)?;
        c.day_restricted = field(f[2], 1, 31, &mut c.days)?;
        field(f[3], 1, 12, &mut c.months)?;
        // 7 is accepted as Sunday
        let mut wd = [false; 8];
        c.weekday_restricted = field(f[4], 0, 7, &mut wd)?;
        for (i, slot) in c.weekdays.iter_mut().enumerate() {
            *slot = wd[i] || (i == 0 && wd[7]);
        }
        Ok(Expr::Cron(c))
    }

    pub(crate) fn is_due(&self, m: &Moment) -> bool {
        let minutes = m.unix.div_euclid(60);
        let hours = m.unix.div_euclid(3600);
        let days = m.unix.div_euclid(86_400);
        match self {
            Expr::EveryMinutes(n) => minutes % i64::from(*n) == 0,
            Expr::EveryHours(n) => m.minute == 0 && hours % i64::from(*n) == 0,
            Expr::EveryDays(n) => m.minute == 0 && m.hour == 0 && days % i64::from(*n) == 0,
            Expr::Cron(c) => {
                if !c.minutes[m.minute as usize]
                    || !c.hours[m.hour as usize]
                    || !c.months[m.month as usize]
                {
                    return false;
                }
                let dom = c.days[m.day as usize];
                let dow = c.weekdays[m.weekday as usize];
                // standard cron: if both day fields are restricted, either may match
                match (c.day_restricted, c.weekday_restricted) {
                    (true, true) => dom || dow,
                    _ => dom && dow,
                }
            }
        }
    }
}

// ----------------------------------------------------------------------
// the schedule
// ----------------------------------------------------------------------

struct Entry {
    name: String,
    expr: String,
    make: Box<dyn Fn() -> OrmResult<NewJob> + Send + Sync>,
    environments: Option<Vec<String>>,
}

#[derive(Default)]
pub struct Schedule {
    entries: Vec<Entry>,
}

impl Schedule {
    pub fn new() -> Self {
        Self::default()
    }

    /// Dispatch a `J` whenever `expr` is due. `name` identifies the task
    /// (config, env overrides, the unique key): letters, digits, `_`, `-`.
    pub fn job<J: Job>(
        mut self,
        name: &str,
        expr: &str,
        make: impl Fn() -> J + Send + Sync + 'static,
    ) -> Self {
        self.entries.push(Entry {
            name: name.to_string(),
            expr: expr.to_string(),
            make: Box::new(move || PendingDispatch::new(make()).into_new_job()),
            environments: None,
        });
        self
    }

    /// Restrict the task you just added to these environments (the value
    /// of `APP_ENV`, `development` when unset).
    pub fn only_in(mut self, environments: &[&str]) -> Self {
        if let Some(e) = self.entries.last_mut() {
            e.environments = Some(environments.iter().map(|s| s.to_string()).collect());
        }
        self
    }

    /// Check every expression now (use at startup to fail early).
    pub fn validate(&self) -> Result<(), String> {
        for e in &self.entries {
            Expr::parse(&e.expr).map_err(|m| format!("task `{}`: {m}", e.name))?;
        }
        Ok(())
    }

    /// Dispatch the tasks due at `now` (Unix seconds). Returns their names.
    pub fn run_at(&self, now: i64) -> OrmResult<Vec<String>> {
        let cfg = config();
        if !cfg.schedule_enabled {
            return Ok(Vec::new());
        }
        let env = std::env::var("APP_ENV").unwrap_or_else(|_| "development".into());
        let m = moment(now);
        let bucket = now.div_euclid(60);
        let conn = Db::get()?;
        let mut fired = Vec::new();

        for e in &self.entries {
            if cfg.schedule_disabled.iter().any(|d| d == &e.name) {
                continue;
            }
            let wrong_env = e
                .environments
                .as_ref()
                .is_some_and(|envs| !envs.iter().any(|x| x.eq_ignore_ascii_case(&env)));
            if wrong_env {
                continue;
            }
            let expr_text = std::env::var(override_var(&e.name)).unwrap_or_else(|_| e.expr.clone());
            let expr = Expr::parse(&expr_text)
                .map_err(|msg| OrmError::Invalid(format!("schedule task `{}`: {msg}", e.name)))?;
            if !expr.is_due(&m) {
                continue;
            }
            let mut job = (e.make)()?;
            job.unique = Some(UniqueSpec {
                key: format!("schedule:{}:{bucket}", e.name),
                window_secs: 120,
                mode: UniqueMode::Ignore,
            });
            dispatch_new(conn.as_executor(), &job)?;
            fired.push(e.name.clone());
        }
        Ok(fired)
    }

    /// `run_at` with the current time.
    pub fn run(&self) -> OrmResult<Vec<String>> {
        self.run_at(crate::util::now_unix())
    }

    /// `(name, expression)` of every task, for `schedule:list`.
    pub fn describe(&self) -> Vec<(String, String)> {
        self.entries
            .iter()
            .map(|e| (e.name.clone(), e.expr.clone()))
            .collect()
    }
}

fn override_var(name: &str) -> String {
    let up: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() {
                c.to_ascii_uppercase()
            } else {
                '_'
            }
        })
        .collect();
    format!("JOBS_SCHEDULE_{up}")
}

#[cfg(test)]
mod tests {
    use super::*;

    // 2024-03-04 (Monday) 08:30:00 UTC
    const MON_0830: i64 = 1_709_541_000;

    fn due(expr: &str, t: i64) -> bool {
        Expr::parse(expr).unwrap().is_due(&moment(t))
    }

    #[test]
    fn moments() {
        let m = moment(MON_0830);
        assert_eq!(
            (m.hour, m.minute, m.day, m.month, m.weekday),
            (8, 30, 4, 3, 1)
        );
        let sun = moment(3 * 86_400); // 1970-01-04, a Sunday
        assert_eq!(sun.weekday, 0);
    }

    #[test]
    fn cron_fields() {
        assert!(due("* * * * *", MON_0830));
        assert!(due("30 8 * * *", MON_0830));
        assert!(!due("0 8 * * *", MON_0830));
        assert!(due("*/15 * * * *", MON_0830));
        assert!(!due("*/20 * * * *", MON_0830));
        assert!(due("0,30 8-9 * * 1-5", MON_0830));
        assert!(!due("30 8 * * 0,6", MON_0830)); // weekend only
        assert!(due("30 8 4 3 *", MON_0830));
        assert!(due("30 8 * * 7,1", MON_0830)); // 7 = Sunday, 1 = Monday
        // day-of-month OR day-of-week when both are restricted
        assert!(due("30 8 1 * 1", MON_0830));
        assert!(!due("30 8 1 * 2", MON_0830));
    }

    #[test]
    fn intervals() {
        let t = (MON_0830 / 3600) * 3600; // top of the hour
        assert!(due("every minute", t + 60));
        assert!(due("every 5 minutes", 300));
        assert!(!due("every 5 minutes", 360));
        assert!(due("hourly", t));
        assert!(!due("hourly", t + 60));
        assert!(due("every 1 hour", 7200));
        assert!(due("daily", 86_400 * 3));
        assert!(!due("daily", 86_400 * 3 + 3600));
    }

    #[test]
    fn bad_expressions() {
        for bad in [
            "",
            "* * * *",
            "60 * * * *",
            "* 24 * * *",
            "* * 0 * *",
            "* * * 13 *",
            "*/0 * * * *",
            "5-1 * * * *",
            "a * * * *",
            "every 0 minutes",
            "every 10 seconds",
            "every fortnight",
            "every 1 2 3",
        ] {
            assert!(Expr::parse(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn override_names() {
        assert_eq!(override_var("daily-report"), "JOBS_SCHEDULE_DAILY_REPORT");
    }
}
