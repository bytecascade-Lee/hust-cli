//! 应用日志
//!
//! 日志默认只写入 `logs/YYYY-MM-DD.log`，不污染标准输出。
//! `-v` 调整文件级别，`-vvv` 额外把日志镜像到标准错误。

pub mod format;
pub mod level;
pub mod policy;
pub mod retention;

pub use level::LogLevel;

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use policy::LoggerPolicy;
use retention::RetentionPolicy;
use tracing_core::Subscriber;
use tracing_log::LogTracer;
use tracing_subscriber::{Layer, fmt::layer, layer::SubscriberExt};

use crate::config::{app_paths, mode};

/// 文件日志目录
pub fn file_dir() -> PathBuf {
    app_paths::logs_dir().to_path_buf()
}

/// 每日滚动本地的日志写入器
#[derive(Clone)]
struct DailyLogWriter {
    inner: Arc<DailyLogWriterInner>,
}

struct DailyLogWriterInner {
    dir: PathBuf,
    state: Mutex<OpenLog>,
}

struct OpenLog {
    date: String,
    file: Option<File>,
}

impl DailyLogWriter {
    fn new(dir: &Path) -> Self {
        Self {
            inner: Arc::new(DailyLogWriterInner {
                dir: dir.to_path_buf(),
                state: Mutex::new(OpenLog {
                    date: String::new(),
                    file: None,
                }),
            }),
        }
    }

    fn write_bytes(&self, buf: &[u8]) -> io::Result<()> {
        let date = crate::common::time::today().to_string();
        let mut state = self
            .inner
            .state
            .lock()
            .map_err(|_| io::Error::other("日志文件锁已中毒"))?;
        if state.date != date || state.file.is_none() {
            fs::create_dir_all(&self.inner.dir)?;
            let path = self.inner.dir.join(format!("{date}.log"));
            let file = OpenOptions::new().create(true).append(true).open(path)?;
            state.date = date;
            state.file = Some(file);
        }
        state
            .file
            .as_mut()
            .expect("日历切换后应已打开日志文件")
            .write_all(buf)
    }

    fn flush_file(&self) -> io::Result<()> {
        let mut state = self
            .inner
            .state
            .lock()
            .map_err(|_| io::Error::other("日志文件锁已中毒"))?;
        if let Some(file) = state.file.as_mut() {
            file.flush()?;
        }
        Ok(())
    }
}

impl Write for DailyLogWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.write_bytes(buf)?;
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        self.flush_file()
    }
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for DailyLogWriter {
    type Writer = DailyLogWriter;

    fn make_writer(&'a self) -> Self::Writer {
        self.clone()
    }
}

/// 构建全局日志订阅器，返回是否成功启用文件日志
fn build_at(
    dir: &Path,
    policy: &LoggerPolicy,
    console_ansi: bool,
) -> (impl Subscriber + use<>, bool) {
    let file_ready = fs::create_dir_all(dir).is_ok();
    let file_layer = file_ready.then(|| {
        layer()
            .event_format(format::LogFormat)
            .with_ansi(false)
            .with_writer(DailyLogWriter::new(dir))
            .with_filter(policy.level.filter())
    });

    let console_layer = policy.console.then(|| {
        layer()
            .event_format(format::LogFormat)
            .with_ansi(console_ansi)
            .with_writer(io::stderr)
            .with_filter(policy.level.filter())
    });

    (
        tracing_subscriber::registry()
            .with(file_layer)
            .with(console_layer),
        file_ready,
    )
}

/// 安装全局订阅器，发布态回收过期日志
pub fn init(verbosity: u8, json_mode: bool) {
    let mut policy = LoggerPolicy::from_verbosity(verbosity);
    if json_mode {
        policy.console = false;
    }
    let dir = file_dir();

    // 回收必须在订阅器构造之前，否则会把当期刚创建的空日志文件删掉
    let report = mode::IS_PROD.then(|| retention::prune(&dir, &policy.retention));

    let caps = crate::console::caps();
    let console_ansi = caps.stderr_tty && caps.color_allowed;
    let (subscriber, file_ready) = build_at(&dir, &policy, console_ansi);
    if let Err(error) = tracing::subscriber::set_global_default(subscriber) {
        eprintln!("警告：初始化日志订阅器失败：{error}");
    }
    if file_ready {
        let _ = LogTracer::init();
    } else {
        eprintln!(
            "警告：文件日志初始化失败，日志目录不可用：{}",
            dir.display()
        );
    }

    if let Some(report) = report {
        report_retention(&report, &policy.retention);
    }

    tracing::info!(
        level = %policy.level,
        console = policy.console,
        dir = %dir.display(),
        "日志已就绪"
    );

    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        tracing::error!("线程 panic：{info}");
        previous(info);
    }));
}

/// 记录一次日志回收结果
fn report_retention(report: &retention::Report, policy: &RetentionPolicy) {
    if report.removed() > 0 {
        tracing::info!(
            empty = report.removed_empty,
            expired = report.removed_expired,
            oversize = report.removed_oversize,
            freed = report.freed,
            "已清理日志文件"
        );
    }
    for (path, error) in &report.failures {
        tracing::warn!(path = %path.display(), "删除日志文件失败：{error}");
    }
    if report.remaining > policy.max_total {
        tracing::warn!(
            remaining = report.remaining,
            limit = policy.max_total,
            "日志清理后仍超出上限，除当前文件外已无内容可删"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(tag: &str) -> PathBuf {
        app_paths::logs_dir().join(format!(
            "logger-{tag}-{}",
            &uuid::Uuid::new_v4().to_string()[..8]
        ))
    }

    #[test]
    fn writes_daily_file_and_applies_level_filter() {
        let dir = scratch("filter");
        let policy = LoggerPolicy::from_verbosity(1);
        let (subscriber, ready) = build_at(&dir, &policy, false);
        assert!(ready, "临时目录应能建立文件日志");

        let dispatch = tracing::Dispatch::new(subscriber);
        tracing::dispatcher::with_default(&dispatch, || {
            tracing::info!("info-visible");
            tracing::debug!("debug-visible");
            tracing::trace!("trace-hidden");
        });

        let file = dir.join(format!("{}.log", crate::common::time::today()));
        let text = fs::read_to_string(&file).expect("读取当日日志文件");
        assert!(text.contains("info-visible"), "{text}");
        assert!(text.contains("debug-visible"), "{text}");
        assert!(!text.contains("trace-hidden"), "{text}");
        assert!(!text.contains('\x1b'), "文件日志不应带 ANSI 颜色");
    }

    #[test]
    fn default_level_filters_debug() {
        let dir = scratch("default");
        let policy = LoggerPolicy::default();
        let (subscriber, ready) = build_at(&dir, &policy, false);
        assert!(ready);

        let dispatch = tracing::Dispatch::new(subscriber);
        tracing::dispatcher::with_default(&dispatch, || {
            tracing::info!("info-visible");
            tracing::debug!("debug-hidden");
        });

        let file = dir.join(format!("{}.log", crate::common::time::today()));
        let text = fs::read_to_string(&file).expect("读取当日日志文件");
        assert!(text.contains("info-visible"), "{text}");
        assert!(!text.contains("debug-hidden"), "{text}");
    }
}
