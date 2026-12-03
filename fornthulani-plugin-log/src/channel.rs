use crate::log_line;
use crate::record::Level;

/// A named channel. Returned by `channel!("name")`.
pub struct Channel {
    name: String,
}

impl Channel {
    pub fn named(name: impl Into<String>) -> Self {
        Self { name: name.into() }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn info(&self, message: impl Into<String>) {
        self.log(Level::Info, message.into());
    }

    pub fn warn(&self, message: impl Into<String>) {
        self.log(Level::Warn, message.into());
    }

    pub fn error(&self, message: impl Into<String>) {
        self.log(Level::Error, message.into());
    }

    pub fn debug(&self, message: impl Into<String>) {
        self.log(Level::Debug, message.into());
    }

    pub fn trace(&self, message: impl Into<String>) {
        self.log(Level::Trace, message.into());
    }

    fn log(&self, level: Level, message: String) {
        log_line(level, &self.name, message);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn channel_keeps_its_name() {
        let c = Channel::named("auth");
        assert_eq!(c.name(), "auth");
    }
}
