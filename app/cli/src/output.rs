//! 终端输出与机器可读 JSON 输出

pub mod card;
pub mod hint;
pub mod icons;
pub mod table;
pub mod theme;

pub use card::Card;
pub use hint::{Hint, HintLevel};
pub use table::Table;
pub use theme::Theme;

use serde::Serialize;
use serde_json::{Value, json};
use unicode_width::{UnicodeWidthChar, UnicodeWidthStr};

use crate::common::time;
use crate::error::AppError;

/// 输出格式
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Human,
    Json,
}

impl Format {
    pub fn from_json(json: bool) -> Self {
        if json { Self::Json } else { Self::Human }
    }
}

/// 输出结果类型
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Type {
    Card(Card),
    Table(Table),
    Hint(Hint),
}

impl From<Card> for Type {
    fn from(value: Card) -> Self {
        Self::Card(value)
    }
}

impl From<Table> for Type {
    fn from(value: Table) -> Self {
        Self::Table(value)
    }
}

impl From<Hint> for Type {
    fn from(value: Hint) -> Self {
        Self::Hint(value)
    }
}

/// 统一输出结果
///
/// `data` 是命令的语义 JSON，`human` 是人类可读呈现；两者由同一份 DTO 生成。
#[derive(Debug, Clone, PartialEq)]
pub struct Output {
    data: Value,
    human: Type,
}

impl Output {
    /// 由语义 DTO 构造输出；人类视图通过 `Into<Type>` 提供
    pub fn new<T: Serialize + ?Sized>(
        data: &T,
        human: impl Into<Type>,
    ) -> Result<Self, AppError> {
        Ok(Self {
            data: serde_json::to_value(data)
                .map_err(|error| AppError::other(format!("序列化输出失败：{error}")))?,
            human: human.into(),
        })
    }

    /// 兼容尚未迁移的命令：暂以展示模型的 JSON 作为数据
    pub fn from_human(human: Type) -> Self {
        let data = human.json();
        Self { data, human }
    }

    pub fn data(&self) -> &Value {
        &self.data
    }

    pub fn human(&self) -> &Type {
        &self.human
    }
}

impl From<Type> for Output {
    fn from(human: Type) -> Self {
        Self::from_human(human)
    }
}

/// 输出渲染接口
///
/// 使用具体类型调用，不引入动态分发，也不使用 RPIT。
pub trait Render {
    fn human(&self, theme: &Theme, width: usize) -> String;
    fn json(&self) -> Value;
}

impl Render for Type {
    fn human(&self, theme: &Theme, width: usize) -> String {
        match self {
            Type::Card(card) => card.human(theme, width),
            Type::Table(table) => table.human(theme, width),
            Type::Hint(hint) => hint.human(theme, width),
        }
    }

    fn json(&self) -> Value {
        match self {
            Type::Card(card) => card.json(),
            Type::Table(table) => table.json(),
            Type::Hint(hint) => hint.json(),
        }
    }
}

/// 成功 JSON 信封；字段顺序固定为 schema / command / ok / meta / data
#[derive(Serialize)]
struct SuccessEnvelope<'a> {
    schema: u8,
    command: &'a str,
    ok: bool,
    meta: EnvelopeMeta,
    data: &'a Value,
}

#[derive(Serialize)]
struct EnvelopeMeta {
    fetched_at: String,
    source: String,
}

/// 输出成功结果到标准输出
pub fn success(result: &Output, format: Format, command: &str, source: &str, no_color: bool) {
    match format {
        Format::Human => {
            let theme = Theme::for_stdout(no_color);
            let width = terminal_width();
            println!("{}", result.human().human(&theme, width));
        }
        Format::Json => {
            let envelope = SuccessEnvelope {
                schema: 1,
                command,
                ok: true,
                meta: EnvelopeMeta {
                    fetched_at: time::now_iso8601(),
                    source: source.to_owned(),
                },
                data: result.data(),
            };
            match serde_json::to_string_pretty(&envelope) {
                Ok(text) => println!("{text}"),
                Err(error) => {
                    let message = format!("序列化输出失败：{error}");
                    eprintln!("  {} {message}", Theme::NoColor.error(icons::ICON_ERROR));
                }
            }
        }
    }
}

/// 输出错误与提示到标准错误
pub fn error(err: &AppError, format: Format, command: Option<&str>, no_color: bool) {
    match format {
        Format::Human => {
            let theme = Theme::for_stderr(no_color);
            eprintln!(
                "  {} {}",
                theme.error(icons::ICON_ERROR),
                theme.error(&format!("错误：{}", err.message()))
            );
            if let Some(hint) = err.hint() {
                eprintln!(
                    "  {} {}",
                    theme.info(icons::ICON_INFO),
                    theme.info(&format!("提示：{hint}"))
                );
            }
        }
        Format::Json => {
            let mut error_obj = serde_json::Map::new();
            error_obj.insert("kind".to_owned(), json!(err.kind().as_str()));
            error_obj.insert("message".to_owned(), json!(err.message()));
            if let Some(hint) = err.hint() {
                error_obj.insert("hint".to_owned(), json!(hint));
            }
            let envelope = json!({
                "schema": 1,
                "command": command,
                "ok": false,
                "error": Value::Object(error_obj),
            });
            let text = serde_json::to_string_pretty(&envelope).unwrap_or_else(|_| "{}".to_owned());
            eprintln!("{text}");
        }
    }
}

/// 当前终端宽度；非终端环境回退为固定宽度
pub fn terminal_width() -> usize {
    const DEFAULT_TERMINAL_WIDTH: usize = 120;
    if !crate::console::caps().stdout_tty {
        return DEFAULT_TERMINAL_WIDTH;
    }
    terminal_size::terminal_size()
        .map(|(width, _)| width.0 as usize)
        .unwrap_or(DEFAULT_TERMINAL_WIDTH)
}

pub(crate) fn display_width(text: &str) -> usize {
    UnicodeWidthStr::width(text)
}

pub(crate) fn pad_right(text: &str, width: usize) -> String {
    let padding = width.saturating_sub(display_width(text));
    format!("{text}{}", " ".repeat(padding))
}

pub(crate) fn pad_left(text: &str, width: usize) -> String {
    let padding = width.saturating_sub(display_width(text));
    format!("{}{text}", " ".repeat(padding))
}

pub(crate) fn truncate(text: &str, max_width: usize) -> String {
    if display_width(text) <= max_width {
        return text.to_owned();
    }
    if max_width == 0 {
        return String::new();
    }
    let ellipsis = '…';
    let ellipsis_width = UnicodeWidthChar::width(ellipsis).unwrap_or(1);
    if max_width <= ellipsis_width {
        return ellipsis.to_string();
    }
    let mut result = String::new();
    let mut width = 0;
    for ch in text.chars() {
        let char_width = UnicodeWidthChar::width(ch).unwrap_or(0);
        if width + char_width + ellipsis_width > max_width {
            break;
        }
        result.push(ch);
        width += char_width;
    }
    result.push(ellipsis);
    result
}

pub(crate) fn wrap_text(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut lines = Vec::new();
    for raw_line in text.split('\n') {
        if raw_line.is_empty() {
            lines.push(String::new());
            continue;
        }
        let mut current = String::new();
        let mut current_width = 0;
        for ch in raw_line.chars() {
            let char_width = UnicodeWidthChar::width(ch).unwrap_or(0);
            if current_width + char_width > width && !current.is_empty() {
                lines.push(std::mem::take(&mut current));
                current_width = 0;
            }
            current.push(ch);
            current_width += char_width;
        }
        lines.push(current);
    }
    if lines.is_empty() {
        lines.push(String::new());
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn truncates_by_display_width() {
        assert_eq!(truncate("abcdef", 10), "abcdef");
        assert_eq!(truncate("abcdef", 4), "abc…");
        assert_eq!(truncate("中文测试", 5), "中文…");
        assert_eq!(truncate("中文测试", 0), "");
    }

    #[test]
    fn pads_by_display_width() {
        assert_eq!(display_width("姓名"), 4);
        assert_eq!(pad_right("姓名", 8), "姓名    ");
        assert_eq!(pad_left("1", 3), "  1");
    }

    #[test]
    fn wraps_text_by_display_width() {
        assert_eq!(wrap_text("中文测试", 4), vec!["中文", "测试"]);
        assert_eq!(wrap_text("a\nb", 5), vec!["a", "b"]);
    }

    #[test]
    fn json_format_flag_maps() {
        assert_eq!(Format::from_json(true), Format::Json);
        assert_eq!(Format::from_json(false), Format::Human);
    }

    #[test]
    fn type_dispatches_without_dynamic_dispatch() {
        let output: Type = Card::new("标题").entry("键", "值").into();
        assert_eq!(output.json()["title"], "标题");
        let text = output.human(&Theme::NoColor, 80);
        assert!(text.contains("键"), "{text}");
    }

    #[test]
    fn width_helper_has_fallback() {
        assert!(terminal_width() > 0);
    }
}
