//! 简短状态提示

use serde_json::{Value, json};

use super::Render;
use super::icons::{ICON_ERROR, ICON_INFO, ICON_SUCCESS, ICON_WARNING};
use super::theme::Theme;

/// 提示级别
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HintLevel {
    Success,
    Info,
    Warning,
    Error,
}

impl HintLevel {
    pub fn as_str(self) -> &'static str {
        match self {
            HintLevel::Success => "success",
            HintLevel::Info => "info",
            HintLevel::Warning => "warning",
            HintLevel::Error => "error",
        }
    }
}

/// 单行状态提示
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hint {
    pub level: HintLevel,
    pub message: String,
}

impl Hint {
    pub fn new(level: HintLevel, message: impl Into<String>) -> Self {
        Self {
            level,
            message: message.into(),
        }
    }

    fn icon(&self) -> &'static str {
        match self.level {
            HintLevel::Success => ICON_SUCCESS,
            HintLevel::Info => ICON_INFO,
            HintLevel::Warning => ICON_WARNING,
            HintLevel::Error => ICON_ERROR,
        }
    }
}

impl Render for Hint {
    fn human(&self, theme: &Theme, _width: usize) -> String {
        let icon = self.icon();
        let styled_icon = match self.level {
            HintLevel::Success => theme.success(icon),
            HintLevel::Info => theme.info(icon),
            HintLevel::Warning => theme.warning(icon),
            HintLevel::Error => theme.error(icon),
        };
        let styled_message = match self.level {
            HintLevel::Success => theme.success(&self.message),
            HintLevel::Info => theme.info(&self.message),
            HintLevel::Warning => theme.warning(&self.message),
            HintLevel::Error => theme.error(&self.message),
        };
        format!("  {styled_icon} {styled_message}")
    }

    fn json(&self) -> Value {
        json!({
            "level": self.level.as_str(),
            "message": self.message,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hint_uses_level_icon() {
        let hint = Hint::new(HintLevel::Success, "已退出登录。");
        let text = hint.human(&Theme::NoColor, 80);
        assert!(text.contains(ICON_SUCCESS), "{text}");
        assert!(text.contains("已退出登录。"), "{text}");
    }

    #[test]
    fn hint_json_contains_level() {
        let hint = Hint::new(HintLevel::Info, "提示");
        assert_eq!(hint.json()["level"], "info");
    }
}
