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

const MAX_CARD_WIDTH: usize = 120;
const MIN_CARD_WIDTH: usize = 12;

impl Render for Card {
    fn human(&self, theme: &Theme, width: usize) -> String {
        let max_box_width = width
            .saturating_sub(2)
            .clamp(MIN_CARD_WIDTH, MAX_CARD_WIDTH);
        let mut heading = self.title.clone();
        if let Some(subtitle) = &self.subtitle {
            heading.push_str(" · ");
            heading.push_str(subtitle);
        }
        let heading_width = display_width(&heading);
        let label_width = self
            .entries
            .iter()
            .map(|(label, _)| display_width(label))
            .max()
            .unwrap_or(0);
        let value_width = self
            .entries
            .iter()
            .map(|(_, value)| value.split('\n').map(display_width).max().unwrap_or(0))
            .max()
            .unwrap_or(0);
        let desired_box_width = (heading_width + 5)
            .max(label_width + value_width + 6)
            .max(MIN_CARD_WIDTH);
        let box_width = desired_box_width.min(max_box_width);
        let inner_width = box_width.saturating_sub(4);
        let heading = truncate(&heading, box_width.saturating_sub(5));
        let fill = box_width.saturating_sub(5 + display_width(&heading));
        let border_top = format!(
            "  {}{} {}{}",
            theme.border("╭─ "),
            theme.title(&heading),
            theme.border(&"─".repeat(fill)),
            theme.border("╮")
        );
        let mut lines = vec![border_top];

        let label_width = label_width.min(inner_width.saturating_sub(2));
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
    fn card_shrinks_to_content_width() {
        let card = Card::new("会话信息").entry("姓名", "张三");
        let text = card.human(&Theme::NoColor, 200);
        let line_width = display_width(text.lines().next().unwrap());
        assert!(line_width <= 20, "卡片不应撑满终端：{text}");
        for line in text.lines() {
            assert_eq!(
                display_width(line),
                line_width,
                "卡片各行宽度应一致：{line:?}"
            );
        }
    }

    #[test]
    fn card_keeps_long_path_on_one_line_within_max_width() {
        let path = "/home/runner/work/hust-cli/hust-cli/data/tests/test-1a6b6f91/nested/qr.png";
        let card = Card::new("二维码信息")
            .subtitle("等待扫码")
            .entry("二维码图片", path);
        let text = card.human(&Theme::NoColor, 120);
        assert!(
            text.lines().any(|line| line.contains(path)),
            "路径不应换行：{text}"
        );
        let line_width = display_width(text.lines().next().unwrap());
        for line in text.lines() {
            assert_eq!(
                display_width(line),
                line_width,
                "卡片各行宽度应一致：{line:?}"
            );
        }
        assert!(line_width <= 120, "卡片超出最大宽度：{line_width}");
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
