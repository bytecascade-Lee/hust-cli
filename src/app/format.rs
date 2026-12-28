//! 应用层展示文本辅助

/// 缺失文本显示为 `-`，保留空字符串
pub(crate) fn text_or_dash(value: Option<&str>) -> String {
    value.unwrap_or("-").to_owned()
}

/// 缺失或空字符串显示为 `-`
pub(crate) fn non_empty_or_dash(value: Option<&str>) -> String {
    value
        .filter(|text| !text.is_empty())
        .unwrap_or("-")
        .to_owned()
}
