use crate::format;
use crate::record::LogRecord;

/// A destination for log records. Implement this to add a backend.
///
/// `write` returns nothing. Logging failure must never fail the request
/// or crash the process — if a backend cannot write, it reports on stderr
/// and returns. This is the same rule `tracing` and `log` follow.
pub trait LogBackend: Send + Sync {
    fn write(&self, record: &LogRecord);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Text,
    Json,
}

impl Format {
    pub(crate) fn render(self, record: &LogRecord) -> String {
        match self {
            Format::Text => format::text(record),
            Format::Json => format::json(record),
        }
    }
}

pub mod file;
