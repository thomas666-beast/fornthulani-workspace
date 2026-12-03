use crate::record::LogRecord;

/// Text format, one line per record, no trailing newline.
pub fn text(record: &LogRecord) -> String {
    let prefix = if record.channel.is_empty() {
        String::new()
    } else {
        format!("[{}] ", record.channel)
    };
    format!(
        "[{}] {}  {}{}",
        record.timestamp,
        record.level.padded(),
        prefix,
        record.message,
    )
}

/// JSON-Lines format: one JSON object per record, no trailing newline.
pub fn json(record: &LogRecord) -> String {
    let channel_display: &str = if record.channel.is_empty() {
        "app"
    } else {
        &record.channel
    };
    let value = serde_json::json!({
        "timestamp": record.timestamp,
        "level": record.level.label(),
        "channel": channel_display,
        "message": record.message,
    });
    serde_json::to_string(&value).unwrap_or_else(|_| {
        format!(
            r#"{{"level":"{}","message":"log serialisation failed"}}"#,
            record.level.label()
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::record::Level;

    fn rec(channel: &'static str, msg: &str) -> LogRecord {
        LogRecord {
            timestamp: "2026-11-16T14:23:44Z".into(),
            level: Level::Info,
            channel: channel.to_string(),
            message: msg.into(),
        }
    }

    #[test]
    fn text_default_channel() {
        let s = text(&rec("", "bookmark created"));
        assert_eq!(s, "[2026-11-16T14:23:44Z]  INFO  bookmark created");
        assert!(!s.contains('\n'));
    }

    #[test]
    fn text_named_channel() {
        let s = text(&rec("auth", "user logged in"));
        assert_eq!(s, "[2026-11-16T14:23:44Z]  INFO  [auth] user logged in");
    }

    #[test]
    fn json_valid_and_single_line() {
        let s = json(&rec("auth", "user logged in"));
        assert!(!s.contains('\n'));
        let v: serde_json::Value = serde_json::from_str(&s).unwrap();
        assert_eq!(v["level"], "INFO");
        assert_eq!(v["channel"], "auth");
        assert_eq!(v["message"], "user logged in");
        assert_eq!(v["timestamp"], "2026-11-16T14:23:44Z");
    }

    #[test]
    fn json_default_channel_is_app() {
        let s = json(&rec("", "hello"));
        let v: serde_json::Value = serde_json::from_str(&s).unwrap();
        assert_eq!(v["channel"], "app");
    }

    #[test]
    fn json_escapes_special_characters() {
        let s = json(&rec("db", "line1\nline2\twith \"quotes\""));
        assert!(!s.contains('\n'));
        let v: serde_json::Value = serde_json::from_str(&s).unwrap();
        assert_eq!(v["message"], "line1\nline2\twith \"quotes\"");
    }
}
