//! Password hashing with Argon2id.
//!
//! ```
//! use fornthulani_plugin_auth::password::{hash_password, verify_password};
//!
//! let phc = hash_password("correct horse battery staple").unwrap();
//! assert!(verify_password("correct horse battery staple", &phc));
//! assert!(!verify_password("wrong", &phc));
//! ```
//!
//! * Argon2id, v0x13, OWASP baseline parameters (19 MiB, t=2, p=1).
//! * Hashes are self-describing PHC strings
//!   (`$argon2id$v=19$m=19456,t=2,p=1$<salt>$<hash>`), so parameters can be
//!   raised later: [`PasswordHasher::needs_rehash`] tells you when to
//!   re-hash a user's password on their next successful login.
//! * 128-bit random salt per hash, from the OS CSPRNG.
//! * Every hash costs ~19 MiB of RAM. fornthulani runs one thread per
//!   connection, so without a cap 1000 concurrent logins could allocate
//!   19 GB. Hashing is therefore gated by a semaphore (default: number of
//!   CPUs); extra callers wait their turn instead of exhausting memory.
//! * [`PasswordHasher::verify_dummy`] lets a login handler spend the same
//!   time when the user does not exist, so response timing does not reveal
//!   which emails are registered.

use crate::util::random_bytes;
use argon2::password_hash::{PasswordHash, PasswordHasher as _, PasswordVerifier, SaltString};
use argon2::{Algorithm, Argon2, Params, Version};
use fornthulani::ThulaniError;
use std::sync::{Arc, Condvar, Mutex, OnceLock};

/// Longest accepted password, in bytes. Argon2 handles long input fine;
/// the cap just stops multi-megabyte "passwords" from being processed.
pub const MAX_PASSWORD_BYTES: usize = 4096;

/// Counting semaphore bounding concurrent Argon2 computations.
struct Gate {
    free: Mutex<usize>,
    cv: Condvar,
}

struct Permit<'a>(&'a Gate);

impl Gate {
    fn new(n: usize) -> Self {
        Self {
            free: Mutex::new(n.max(1)),
            cv: Condvar::new(),
        }
    }

    fn acquire(&self) -> Permit<'_> {
        let mut free = self.free.lock().unwrap_or_else(|e| e.into_inner());
        while *free == 0 {
            free = self.cv.wait(free).unwrap_or_else(|e| e.into_inner());
        }
        *free -= 1;
        Permit(self)
    }
}

impl Drop for Permit<'_> {
    fn drop(&mut self) {
        let mut free = self.0.free.lock().unwrap_or_else(|e| e.into_inner());
        *free += 1;
        self.0.cv.notify_one();
    }
}

/// Argon2id hasher. Cheap to clone (shared state).
#[derive(Clone)]
pub struct PasswordHasher {
    params: Params,
    gate: Arc<Gate>,
    dummy: Arc<OnceLock<String>>,
}

impl Default for PasswordHasher {
    fn default() -> Self {
        Self::new()
    }
}

impl PasswordHasher {
    /// OWASP baseline: m = 19 MiB, t = 2, p = 1.
    pub fn new() -> Self {
        Self::with_params(19 * 1024, 2, 1).expect("default Argon2 params are valid")
    }

    /// Custom cost: `memory_kib`, `iterations`, `parallelism`.
    /// Refuses parameters below OWASP minimums (m >= 7 MiB, t >= 1).
    pub fn with_params(
        memory_kib: u32,
        iterations: u32,
        parallelism: u32,
    ) -> Result<Self, ThulaniError> {
        if memory_kib < 7 * 1024 || iterations < 1 || parallelism < 1 {
            return Err(ThulaniError::Internal(
                "argon2 parameters below the OWASP minimum".into(),
            ));
        }
        let params = Params::new(memory_kib, iterations, parallelism, None)
            .map_err(|e| ThulaniError::Internal(format!("invalid argon2 params: {e}")))?;
        let cpus = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(4);
        Ok(Self {
            params,
            gate: Arc::new(Gate::new(cpus)),
            dummy: Arc::new(OnceLock::new()),
        })
    }

    /// Max number of hashes computed at the same time.
    pub fn max_concurrent(mut self, n: usize) -> Self {
        self.gate = Arc::new(Gate::new(n));
        self
    }

    fn argon(&self) -> Argon2<'static> {
        Argon2::new(Algorithm::Argon2id, Version::V0x13, self.params.clone())
    }

    /// Hash a password into a PHC string to store in the database.
    pub fn hash(&self, password: &str) -> Result<String, ThulaniError> {
        if password.len() > MAX_PASSWORD_BYTES {
            return Err(ThulaniError::Unprocessable("password is too long".into()));
        }
        let salt = SaltString::encode_b64(&random_bytes::<16>())
            .map_err(|e| ThulaniError::Internal(format!("salt encoding: {e}")))?;
        let _permit = self.gate.acquire();
        self.argon()
            .hash_password(password.as_bytes(), &salt)
            .map(|h| h.to_string())
            .map_err(|e| ThulaniError::Internal(format!("argon2 hashing failed: {e}")))
    }

    /// `true` iff `password` matches `phc`. A malformed or non-Argon2 hash
    /// is treated as a mismatch (and logged), never as a match.
    pub fn verify(&self, password: &str, phc: &str) -> bool {
        if password.len() > MAX_PASSWORD_BYTES {
            return false;
        }
        let parsed = match PasswordHash::new(phc) {
            Ok(p) => p,
            Err(e) => {
                eprintln!("[fornthulani-auth] unparseable password hash: {e}");
                return false;
            }
        };
        if parsed.algorithm.as_str() != "argon2id" {
            eprintln!("[fornthulani-auth] refusing non-argon2id hash");
            return false;
        }
        let _permit = self.gate.acquire();
        // Comparison of the derived hash is constant-time inside the crate.
        self.argon()
            .verify_password(password.as_bytes(), &parsed)
            .is_ok()
    }

    /// Burn the same time as a real `verify`, for unknown usernames.
    /// Always returns `false`.
    pub fn verify_dummy(&self, password: &str) -> bool {
        let phc = self
            .dummy
            .get_or_init(|| self.hash("fornthulani-dummy-password").unwrap_or_default());
        let _ = self.verify(password, phc);
        false
    }

    /// `true` if `phc` was produced with different (usually older, weaker)
    /// settings than this hasher. Re-hash after a successful login.
    pub fn needs_rehash(&self, phc: &str) -> bool {
        let Ok(parsed) = PasswordHash::new(phc) else {
            return true;
        };
        if parsed.algorithm.as_str() != "argon2id" || parsed.version != Some(0x13) {
            return true;
        }
        match Params::try_from(&parsed) {
            Ok(p) => {
                p.m_cost() != self.params.m_cost()
                    || p.t_cost() != self.params.t_cost()
                    || p.p_cost() != self.params.p_cost()
            }
            Err(_) => true,
        }
    }
}

fn global() -> &'static PasswordHasher {
    static H: OnceLock<PasswordHasher> = OnceLock::new();
    H.get_or_init(PasswordHasher::new)
}

/// Hash with the default process-wide [`PasswordHasher`].
pub fn hash_password(password: &str) -> Result<String, ThulaniError> {
    global().hash(password)
}

/// Verify with the default process-wide [`PasswordHasher`].
pub fn verify_password(password: &str, phc: &str) -> bool {
    global().verify(password, phc)
}

/// Timing-equaliser with the default process-wide [`PasswordHasher`].
pub fn verify_dummy(password: &str) -> bool {
    global().verify_dummy(password)
}

/// Rehash check with the default process-wide [`PasswordHasher`].
pub fn needs_rehash(phc: &str) -> bool {
    global().needs_rehash(phc)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fast() -> PasswordHasher {
        PasswordHasher::with_params(7 * 1024, 1, 1).unwrap()
    }

    #[test]
    fn hash_and_verify() {
        let h = fast();
        let phc = h.hash("s3cret").unwrap();
        assert!(phc.starts_with("$argon2id$v=19$m=7168,t=1,p=1$"));
        assert!(h.verify("s3cret", &phc));
        assert!(!h.verify("s3cret ", &phc));
        assert!(!h.verify("", &phc));
    }

    #[test]
    fn salts_differ() {
        let h = fast();
        assert_ne!(h.hash("x").unwrap(), h.hash("x").unwrap());
    }

    #[test]
    fn garbage_hash_never_matches() {
        let h = fast();
        assert!(!h.verify("x", ""));
        assert!(!h.verify("x", "plaintext"));
        assert!(!h.verify("x", "$argon2i$v=19$m=7168,t=1,p=1$c2FsdHNhbHQ$aGFzaA"));
    }

    #[test]
    fn rehash_detection() {
        let weak = fast();
        let strong = PasswordHasher::with_params(8 * 1024, 2, 1).unwrap();
        let phc = weak.hash("pw").unwrap();
        assert!(!weak.needs_rehash(&phc));
        assert!(strong.needs_rehash(&phc));
        assert!(strong.verify("pw", &phc), "old hashes still verify");
        assert!(strong.needs_rehash("not a hash"));
    }

    #[test]
    fn rejects_weak_params_and_long_passwords() {
        assert!(PasswordHasher::with_params(1024, 1, 1).is_err());
        let h = fast();
        assert!(h.hash(&"a".repeat(MAX_PASSWORD_BYTES + 1)).is_err());
    }

    #[test]
    fn dummy_is_false() {
        assert!(!fast().verify_dummy("anything"));
    }
}
