//! 日志可配项

use super::level::LogLevel;
use super::retention::RetentionPolicy;

/// 日志配置
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LoggerPolicy {
    /// 文件层与终端镜像层级别
    pub level: LogLevel,
    /// 是否在 `-vvv` 时将日志镜像到标准错误
    pub console: bool,
    /// 文本日志目录的回收策略
    pub retention: RetentionPolicy,
}

impl Default for LoggerPolicy {
    fn default() -> Self {
        Self::from_verbosity(0)
    }
}

impl LoggerPolicy {
    /// 按 `-v` 次数生成策略
    ///
    /// - 默认：文件 `INFO`
    /// - `-v`：文件 `DEBUG`
    /// - `-vv`：文件 `TRACE`
    /// - `-vvv` 及以上：文件 `TRACE`，同时镜像到标准错误
    pub fn from_verbosity(verbosity: u8) -> Self {
        let (level, console) = match verbosity {
            0 => (LogLevel::Info, false),
            1 => (LogLevel::Debug, false),
            2 => (LogLevel::Trace, false),
            _ => (LogLevel::Trace, true),
        };
        Self {
            level,
            console,
            retention: RetentionPolicy::DEFAULT,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verbosity_selects_level_and_console() {
        assert_eq!(
            LoggerPolicy::from_verbosity(0),
            LoggerPolicy {
                level: LogLevel::Info,
                console: false,
                retention: RetentionPolicy::DEFAULT,
            }
        );
        assert_eq!(LoggerPolicy::from_verbosity(1).level, LogLevel::Debug);
        assert!(!LoggerPolicy::from_verbosity(1).console);
        assert_eq!(LoggerPolicy::from_verbosity(2).level, LogLevel::Trace);
        assert!(!LoggerPolicy::from_verbosity(2).console);
        assert_eq!(LoggerPolicy::from_verbosity(3).level, LogLevel::Trace);
        assert!(LoggerPolicy::from_verbosity(3).console);
        assert!(LoggerPolicy::from_verbosity(9).console);
    }
}
