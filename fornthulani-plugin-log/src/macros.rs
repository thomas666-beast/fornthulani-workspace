//! The logging macros. Exported at the crate root so projects that depend
//! on this crate can call them from any file.

/// Log at INFO level to the default channel (app.log).
#[macro_export]
macro_rules! info {
    ($($arg:tt)*) => {
        $crate::log_line($crate::Level::Info, "", format!($($arg)*))
    };
}

/// Log at WARN level to the default channel (app.log).
#[macro_export]
macro_rules! warn {
    ($($arg:tt)*) => {
        $crate::log_line($crate::Level::Warn, "", format!($($arg)*))
    };
}

/// Log at ERROR level to the default channel (app.log).
#[macro_export]
macro_rules! error {
    ($($arg:tt)*) => {
        $crate::log_line($crate::Level::Error, "", format!($($arg)*))
    };
}

/// Log at DEBUG level to the default channel (app.log).
#[macro_export]
macro_rules! debug {
    ($($arg:tt)*) => {
        $crate::log_line($crate::Level::Debug, "", format!($($arg)*))
    };
}

/// Log at TRACE level to the default channel (app.log).
#[macro_export]
macro_rules! trace {
    ($($arg:tt)*) => {
        $crate::log_line($crate::Level::Trace, "", format!($($arg)*))
    };
}

/// Select a named channel:
///
/// ```ignore
/// channel!("auth").info(format!("user {id} logged in"));
/// channel!("auth").warn(format!("invalid key for ip={ip}"));
/// channel!("db").debug(format!("query took {ms}ms"));
/// ```
#[macro_export]
macro_rules! channel {
    ($name:literal) => {
        $crate::Channel::named($name)
    };
}
