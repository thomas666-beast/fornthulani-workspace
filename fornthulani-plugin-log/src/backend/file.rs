use crate::backend::{Format, LogBackend};
use crate::record::LogRecord;
use std::fs::{File as StdFile, OpenOptions};
use std::io::{self, Write};
use std::path::Path;
use std::sync::Mutex;

/// Append-only file backend. Creates the parent directory if missing,
/// opens in append mode, one write per record.
///
/// Rotation is not implemented. If you need rotation, point the path at
/// something a logrotate config manages, or reach for a future crate.
pub struct File {
    handle: Mutex<StdFile>,
    format: Format,
}

impl File {
    pub fn open(path: impl AsRef<Path>) -> io::Result<Self> {
        Self::open_with_format(path, Format::Text)
    }

    pub fn open_with_format(path: impl AsRef<Path>, format: Format) -> io::Result<Self> {
        let path = path.as_ref();
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }
        let file = OpenOptions::new().create(true).append(true).open(path)?;
        Ok(Self {
            handle: Mutex::new(file),
            format,
        })
    }
}

impl LogBackend for File {
    fn write(&self, record: &LogRecord) {
        let line = self.format.render(record);
        let mut guard = match self.handle.lock() {
            Ok(g) => g,
            Err(e) => e.into_inner(),
        };
        if let Err(e) = writeln!(guard, "{line}") {
            eprintln!("[fornthulani-plugin-log] file write failed: {e}");
        }
    }
}

/// File and stdout at the same time, for development.
pub struct FileAndStdout {
    file: File,
}

impl FileAndStdout {
    pub fn open_with_format(path: impl AsRef<Path>, format: Format) -> io::Result<Self> {
        Ok(Self {
            file: File::open_with_format(path, format)?,
        })
    }
}

impl LogBackend for FileAndStdout {
    fn write(&self, record: &LogRecord) {
        let line = self.file.format.render(record);
        let mut handle = match self.file.handle.lock() {
            Ok(g) => g,
            Err(e) => e.into_inner(),
        };
        if let Err(e) = writeln!(handle, "{line}") {
            eprintln!("[fornthulani-plugin-log] file write failed: {e}");
        }
        println!("{line}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::Level;

    fn tmpfile(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("fornthulani-log-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir.join(name)
    }

    #[test]
    fn file_writes_one_line_per_record() {
        let path = tmpfile("writes.log");
        let _ = std::fs::remove_file(&path);
        let f = File::open(&path).unwrap();
        f.write(&LogRecord::now(Level::Info, "", "first"));
        f.write(&LogRecord::now(Level::Warn, "auth", "second"));
        let content = std::fs::read_to_string(&path).unwrap();
        let lines: Vec<&str> = content.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].contains("first"));
        assert!(lines[1].contains("[auth] second"));
    }

    #[test]
    fn file_creates_parent_directories() {
        let path = tmpfile("nested/deep/app.log");
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_dir_all(path.parent().unwrap().parent().unwrap());
        let f = File::open(&path).unwrap();
        f.write(&LogRecord::now(Level::Info, "", "x"));
        assert!(path.exists());
    }

    #[test]
    fn file_appends_across_reopens() {
        let path = tmpfile("append.log");
        let _ = std::fs::remove_file(&path);
        {
            let f = File::open(&path).unwrap();
            f.write(&LogRecord::now(Level::Info, "", "one"));
        }
        {
            let f = File::open(&path).unwrap();
            f.write(&LogRecord::now(Level::Info, "", "two"));
        }
        let content = std::fs::read_to_string(&path).unwrap();
        assert_eq!(content.lines().count(), 2);
    }

    #[test]
    fn json_format_emits_one_json_per_line() {
        let path = tmpfile("json.log");
        let _ = std::fs::remove_file(&path);
        let f = File::open_with_format(&path, Format::Json).unwrap();
        f.write(&LogRecord::now(Level::Info, "auth", "hi"));
        let content = std::fs::read_to_string(&path).unwrap();
        let line = content.lines().next().unwrap();
        let v: serde_json::Value = serde_json::from_str(line).unwrap();
        assert_eq!(v["level"], "INFO");
        assert_eq!(v["channel"], "auth");
    }
}
