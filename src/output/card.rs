//! 圆角信息卡片

use serde_json::{Value, json};

use super::theme::Theme;
use super::{Render, display_width, pad_right, truncate, wrap_text};

/// 标题 + 副标题 + 键值对的信息卡片
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Card {
    pub title: String,
    pub subtitle: Option<String>,
    pub entries: Vec<(String, String)>,
}

impl Card {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            subtitle: None,
            entries: Vec::new(),
        }
    }

    pub fn subtitle(mut self, subtitle: impl Into<String>) -> Self {
        self.subtitle = Some(subtitle.into());
        self
    }

    pub fn entry(mut self, label: impl Into<String>, value: impl Into<String>) -> Self {
        self.entries.push((label.into(), value.into()));
        self
    }

    pub fn push_entry(&mut self, label: impl Into<String>, value: impl Into<String>) {
        self.entries.push((label.into(), value.into()));
    }
}

const MAX_CARD_WIDTH: usize = 88;

impl Render for Card {
    fn human(&self, theme: &Theme, width: usize) -> String {
        let box_width = width.saturating_sub(2).clamp(24, MAX_CARD_WIDTH);
        let inner_width = box_width.saturating_sub(4);
        let mut heading = self.title.clone();
        if let Some(subtitle) = &self.subtitle {
            heading.push_str(" · ");
            heading.push_str(subtitle);
        }
        let heading = truncate(&heading, box_width.saturating_sub(5));
        let heading_width = display_width(&heading);
        let fill = box_width.saturating_sub(5 + heading_width);
        let border_top = format!(
            "  {}{} {}",
            theme.border("╭─ "),
            theme.heading(&heading),
            theme.border(&"─".repeat(fill))
        );
        let mut lines = vec![format!("{border_top}╮")];

        let label_width = self
            .entries
            .iter()
            .map(|(label, _)| display_width(label))
            .max()
            .unwrap_or(0)
            .min(inner_width.saturating_sub(2));
        let value_width = inner_width.saturating_sub(label_width + 2).max(1);

        for (label, value) in &self.entries {
            let label_plain = pad_right(&truncate(label, label_width), label_width);
            let value_lines = wrap_text(value, value_width);
            for (line_index, value_line) in value_lines.iter().enumerate() {
                let (plain, styled) = if line_index == 0 {
                    let plain = format!("{label_plain}  {value_line}");
                    let styled = format!("{}  {value_line}", theme.label(&label_plain));
                    (plain, styled)
                } else {
                    let prefix = " ".repeat(label_width + 2);
                    let plain = format!("{prefix}{value_line}");
                    let styled = plain.clone();
                    (plain, styled)
                };
                let padding = inner_width.saturating_sub(display_width(&plain));
                lines.push(format!(
                    "  {} {}{} {}",
                    theme.border("│"),
                    styled,
                    " ".repeat(padding),
                    theme.border("│")
                ));
            }
        }

        lines.push(format!(
            "  {}",
            theme.border(&format!("╰{}╯", "─".repeat(box_width.saturating_sub(2))))
        ));
        lines.join("\n")
    }

    fn json(&self) -> Value {
        let entries: Vec<Value> = self
            .entries
            .iter()
            .map(|(label, value)| json!({ "label": label, "value": value }))
            .collect();
        json!({
            "title": self.title,
            "subtitle": self.subtitle,
            "entries": entries,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_card_with_aligned_entries() {
        let card = Card::new("会话信息")
            .subtitle("已登录")
            .entry("姓名", "张三")
            .entry("学号", "U000000001");
        let text = card.human(&Theme::NoColor, 60);
        assert!(text.contains("会话信息 · 已登录"), "{text}");
        assert!(text.contains("姓名"), "{text}");
        assert!(text.contains("张三"), "{text}");
        assert!(text.contains("学号"), "{text}");
        assert!(text.contains("U000000001"), "{text}");
        for line in text.lines() {
            assert!(line.starts_with("  "), "卡片行应统一缩进：{line:?}");
        }
    }

    #[test]
    fn card_json_contains_entries() {
        let card = Card::new("会话信息").entry("姓名", "张三");
        let value = card.json();
        assert_eq!(value["title"], "会话信息");
        assert_eq!(value["entries"][0]["label"], "姓名");
        assert_eq!(value["entries"][0]["value"], "张三");
    }
}
