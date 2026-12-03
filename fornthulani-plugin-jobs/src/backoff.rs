//! Retry delays.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Debug, Clone)]
enum Kind {
    /// Explicit delays per attempt; the last one repeats.
    Schedule(Vec<u64>),
    /// `base * factor^(attempt-1)`.
    Exponential {
        base: u64,
        factor: u64,
    },
    /// `step * attempt`.
    Linear {
        step: u64,
    },
    Custom(fn(u32) -> u64),
}

/// How long to wait before attempt N+1 after attempt N failed.
///
/// ```ignore
/// Backoff::exponential(10).max(3600).jitter(true)
/// Backoff::schedule(&[30, 120, 600])      // the default
/// Backoff::linear(60)
/// Backoff::custom(|attempt| attempt as u64 * attempt as u64 * 5)
/// ```
#[derive(Debug, Clone)]
pub struct Backoff {
    kind: Kind,
    max_secs: Option<u64>,
    jitter: bool,
}

impl Default for Backoff {
    /// 30 s, 120 s, then 600 s for every later attempt.
    fn default() -> Self {
        Backoff::schedule(&[30, 120, 600])
    }
}

impl Backoff {
    pub fn schedule(secs: &[u64]) -> Self {
        let secs = if secs.is_empty() {
            vec![30]
        } else {
            secs.to_vec()
        };
        Backoff {
            kind: Kind::Schedule(secs),
            max_secs: None,
            jitter: false,
        }
    }

    /// Doubles every attempt, starting at `base_secs`.
    pub fn exponential(base_secs: u64) -> Self {
        Backoff {
            kind: Kind::Exponential {
                base: base_secs,
                factor: 2,
            },
            max_secs: None,
            jitter: false,
        }
    }

    pub fn linear(step_secs: u64) -> Self {
        Backoff {
            kind: Kind::Linear { step: step_secs },
            max_secs: None,
            jitter: false,
        }
    }

    /// `f(attempt)` returns seconds; `attempt` starts at 1.
    pub fn custom(f: fn(u32) -> u64) -> Self {
        Backoff {
            kind: Kind::Custom(f),
            max_secs: None,
            jitter: false,
        }
    }

    /// Never wait longer than this.
    pub fn max(mut self, secs: u64) -> Self {
        self.max_secs = Some(secs);
        self
    }

    /// Spread each delay by ±20% so a burst of failures does not retry in
    /// lock-step (thundering herd).
    pub fn jitter(mut self, on: bool) -> Self {
        self.jitter = on;
        self
    }

    /// Seconds to wait after `attempt` attempts (1-based) have failed.
    pub fn delay_secs(&self, attempt: u32) -> u64 {
        let attempt = attempt.max(1);
        let mut d = match &self.kind {
            Kind::Schedule(v) => v[(attempt as usize - 1).min(v.len() - 1)],
            Kind::Exponential { base, factor } => {
                let mut d = *base;
                for _ in 1..attempt.min(40) {
                    d = d.saturating_mul(*factor);
                }
                d
            }
            Kind::Linear { step } => step.saturating_mul(u64::from(attempt)),
            Kind::Custom(f) => f(attempt),
        };
        if let Some(m) = self.max_secs {
            d = d.min(m);
        }
        if self.jitter && d > 0 {
            let spread = d as f64 * 0.2;
            let offset = (unit_random() * 2.0 - 1.0) * spread;
            d = ((d as f64 + offset).round().max(1.0)) as u64;
            if let Some(m) = self.max_secs {
                d = d.min(m);
            }
        }
        d
    }
}

/// A cheap value in `[0, 1)`. Not cryptographic; only used for jitter.
fn unit_random() -> f64 {
    use std::collections::hash_map::RandomState;
    use std::hash::{BuildHasher, Hasher};
    static N: AtomicU64 = AtomicU64::new(0);
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let mut h = RandomState::new().build_hasher();
    h.write_u64(nanos);
    h.write_u64(N.fetch_add(1, Ordering::Relaxed));
    (h.finish() >> 11) as f64 / (1u64 << 53) as f64
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn default_is_30_120_600() {
        let b = Backoff::default();
        assert_eq!(
            [1, 2, 3, 4, 10].map(|a| b.delay_secs(a)),
            [30, 120, 600, 600, 600]
        );
    }

    #[test]
    fn exponential_linear_custom_and_cap() {
        let e = Backoff::exponential(10);
        assert_eq!([1, 2, 3, 4].map(|a| e.delay_secs(a)), [10, 20, 40, 80]);
        assert_eq!(Backoff::exponential(10).max(50).delay_secs(4), 50);
        // huge attempt numbers saturate instead of overflowing
        let _ = Backoff::exponential(10).delay_secs(u32::MAX);
        let l = Backoff::linear(60);
        assert_eq!([1, 2, 3].map(|a| l.delay_secs(a)), [60, 120, 180]);
        assert_eq!(Backoff::custom(|a| u64::from(a) * 7).delay_secs(3), 21);
        assert_eq!(Backoff::schedule(&[]).delay_secs(1), 30);
    }

    #[test]
    fn jitter_stays_within_20_percent_and_under_the_cap() {
        let b = Backoff::schedule(&[100]).jitter(true);
        for _ in 0..200 {
            let d = b.delay_secs(1);
            assert!((80..=120).contains(&d), "{d}");
        }
        let capped = Backoff::schedule(&[100]).jitter(true).max(100);
        for _ in 0..200 {
            assert!(capped.delay_secs(1) <= 100);
        }
    }
}
