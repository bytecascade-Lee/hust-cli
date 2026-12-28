//! HTML 解析公共工具

use scraper::{ElementRef, Selector};

use crate::error::AppError;

/// 解析 CSS 选择器；`context` 用于拼接错误前缀（如“校园网页面”）
pub(crate) fn selector(expr: &str, context: &str) -> Result<Selector, AppError> {
    Selector::parse(expr)
        .map_err(|e| AppError::upstream(format!("{context} HTML 解析失败：{e}")))
}

/// 将元素文本折叠为单空格分隔的显示文本
pub(crate) fn normalized_text(element: ElementRef<'_>) -> String {
    collapse_whitespace(&element.text().collect::<Vec<_>>().join(" "))
}

/// 去除控制字符与图标字体私有区字符后，将元素文本折叠为单空格分隔的显示文本
pub(crate) fn normalized_text_without_icons(element: ElementRef<'_>) -> String {
    let cleaned: String = element
        .text()
        .flat_map(str::chars)
        .filter(|ch| !is_icon_char(*ch))
        .collect();
    collapse_whitespace(&cleaned)
}

fn collapse_whitespace(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn is_icon_char(ch: char) -> bool {
    ch.is_control() || matches!(ch, '\u{E000}'..='\u{F8FF}' | '\u{F0000}'..='\u{FFFFD}')
}
