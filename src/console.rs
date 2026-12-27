//! 终端能力：进程内判定一次，之后只提供只读结果
//!
//! 本二进制是控制台子系统程序，不存在 GUI 进程需要 `AttachConsole` 的场景，
//! 因此这里只探测标准流是否连接终端，并统一处理颜色环境变量。

use std::io::IsTerminal;
use std::sync::LazyLock;

/// 当前进程的终端能力
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Caps {
    /// stdin 是否为终端
    pub stdin_tty: bool,
    /// stdout 是否为终端
    pub stdout_tty: bool,
    /// stderr 是否为终端
    pub stderr_tty: bool,
    /// 是否允许 ANSI 颜色（未设置 `NO_COLOR` 且 `TERM != dumb`）
    pub color_allowed: bool,
}

impl Caps {
    /// 是否允许进行交互输入：stdin 与 stderr 都必须连接终端
    pub fn interactive(&self) -> bool {
        self.stdin_tty && self.stderr_tty
    }
}

static CAPS: LazyLock<Caps> = LazyLock::new(detect);

/// 在进程启动阶段触发一次判定；后续调用均返回同一结果
pub fn init() -> Caps {
    caps()
}

/// 获取已经判定的终端能力；尚未调用 [`init`] 时按需判定
pub fn caps() -> Caps {
    *CAPS
}

fn detect() -> Caps {
    Caps {
        stdin_tty: std::io::stdin().is_terminal(),
        stdout_tty: std::io::stdout().is_terminal(),
        stderr_tty: std::io::stderr().is_terminal(),
        color_allowed: color_allowed(),
    }
}

/// 遵循 `NO_COLOR` 与 `TERM=dumb`
fn color_allowed() -> bool {
    std::env::var_os("NO_COLOR").is_none()
        && std::env::var("TERM").map_or(true, |term| term != "dumb")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interactive_requires_stdin_and_stderr_tty() {
        let caps = Caps {
            stdin_tty: true,
            stdout_tty: false,
            stderr_tty: true,
            color_allowed: false,
        };
        assert!(caps.interactive());

        let caps = Caps {
            stderr_tty: false,
            ..caps
        };
        assert!(!caps.interactive());
    }
}
