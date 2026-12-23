//! 终端主题与 ANSI 样式
//!
//! 颜色关闭时使用 `NoColor` 主题，调用方不需要额外判断是否着色。

use std::io::IsTerminal;

use anstyle::{AnsiColor, Color, Style};

/// 终端主题
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Theme {
    /// 默认 ANSI 配色
    Default,
    /// 无颜色输出
    NoColor,
}

impl Theme {
    /// 根据参数、终端能力与标准环境变量选择主题
    pub fn resolve(no_color: bool, is_terminal: bool) -> Self {
        if no_color || !is_terminal || no_color_env() || term_is_dumb() {
            Self::NoColor
        } else {
            Self::Default
        }
    }

    /// 当前是否启用颜色
    pub fn is_color(self) -> bool {
        matches!(self, Self::Default)
    }

    /// 对文本应用 ANSI 样式
    pub fn paint(self, text: &str, style: Style) -> String {
        if !self.is_color() || style == Style::new() {
            return text.to_owned();
        }
        format!("{}{}{}", style.render(), text, style.render_reset())
    }

    /// 卡片与表格标题样式（加粗）
    pub fn title(self, text: &str) -> String {
        self.paint(
            text,
            Style::new()
                .fg_color(Some(Color::Ansi(AnsiColor::Cyan)))
                .bold(),
        )
    }

    /// 副标题样式
    pub fn subtitle(self, text: &str) -> String {
        self.paint(
            text,
            Style::new().fg_color(Some(Color::Ansi(AnsiColor::BrightBlack))),
        )
    }

    /// 边框样式
    pub fn border(self, text: &str) -> String {
        self.paint(
            text,
            Style::new().fg_color(Some(Color::Ansi(AnsiColor::BrightBlack))),
        )
    }

    /// 卡片标签样式
    pub fn label(self, text: &str) -> String {
        self.paint(
            text,
            Style::new().fg_color(Some(Color::Ansi(AnsiColor::Cyan))),
        )
    }

    /// 表格表头样式
    pub fn table_header(self, text: &str) -> String {
        self.paint(
            text,
            Style::new()
                .fg_color(Some(Color::Ansi(AnsiColor::Cyan)))
                .bold(),
        )
    }

    /// 表格序号样式
    pub fn table_index(self, text: &str) -> String {
        self.paint(
            text,
            Style::new().fg_color(Some(Color::Ansi(AnsiColor::BrightBlack))),
        )
    }

    /// 弱化文本样式
    pub fn muted(self, text: &str) -> String {
        self.paint(
            text,
            Style::new().fg_color(Some(Color::Ansi(AnsiColor::BrightBlack))),
        )
    }

    /// 成功样式
    pub fn success(self, text: &str) -> String {
        self.paint(
            text,
            Style::new().fg_color(Some(Color::Ansi(AnsiColor::Green))),
        )
    }

    /// 信息样式
    pub fn info(self, text: &str) -> String {
        self.paint(
            text,
            Style::new().fg_color(Some(Color::Ansi(AnsiColor::Cyan))),
        )
    }

    /// 警告样式
    pub fn warning(self, text: &str) -> String {
        self.paint(
            text,
            Style::new().fg_color(Some(Color::Ansi(AnsiColor::Yellow))),
        )
    }

    /// 错误样式
    pub fn error(self, text: &str) -> String {
        self.paint(
            text,
            Style::new().fg_color(Some(Color::Ansi(AnsiColor::Red))),
        )
    }

    /// 按当前输出流探测默认主题
    pub fn for_stdout(no_color: bool) -> Self {
        Self::resolve(no_color, std::io::stdout().is_terminal())
    }

    /// 按错误输出流探测默认主题
    pub fn for_stderr(no_color: bool) -> Self {
        Self::resolve(no_color, std::io::stderr().is_terminal())
    }
}

fn no_color_env() -> bool {
    std::env::var_os("NO_COLOR").is_some()
}

fn term_is_dumb() -> bool {
    std::env::var("TERM").is_ok_and(|term| term == "dumb")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_color_theme_leaves_text_unchanged() {
        let theme = Theme::NoColor;
        assert_eq!(theme.title("标题"), "标题");
        assert_eq!(theme.border("─"), "─");
        assert!(!theme.is_color());
    }

    #[test]
    fn default_theme_applies_ansi_codes() {
        let theme = Theme::Default;
        let styled = theme.title("标题");
        assert!(styled.contains("\x1b["), "{styled:?}");
        assert!(styled.contains("\x1b[1"), "标题应加粗：{styled:?}");
        assert!(styled.contains("标题"));
        assert!(styled.ends_with("\x1b[0m") || styled.contains("\x1b[0m"));
    }

    #[test]
    fn resolve_disables_color_when_requested_or_not_tty() {
        assert_eq!(Theme::resolve(true, true), Theme::NoColor);
        assert_eq!(Theme::resolve(false, false), Theme::NoColor);
    }
}
