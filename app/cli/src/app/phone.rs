//! phone 命令处理

use std::path::Path;

use serde::Serialize;

use crate::app::session::Session;
use crate::cli::phone::PhoneArgs;
use crate::error::AppError;
use crate::output::{Hint, HintLevel, Output, Table, Type};
use crate::providers::hkwxy;
use crate::providers::phone::{self, PhoneEntry};

/// 电话条目
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PhoneEntryData {
    pub unit_name: String,
    pub telephone: String,
}

impl From<&PhoneEntry> for PhoneEntryData {
    fn from(entry: &PhoneEntry) -> Self {
        Self {
            unit_name: entry.unit_name.clone(),
            telephone: entry.telephone.clone(),
        }
    }
}

/// 电话列表
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct PhoneListData {
    pub keyword: Option<String>,
    pub entries: Vec<PhoneEntryData>,
}

impl PhoneListData {
    pub fn new(entries: &[PhoneEntry], keyword: &str) -> Self {
        let keyword = keyword.trim();
        Self {
            keyword: (!keyword.is_empty()).then(|| keyword.to_owned()),
            entries: entries.iter().map(PhoneEntryData::from).collect(),
        }
    }
}

pub async fn run(args: PhoneArgs, dump_dir: Option<&Path>) -> Result<Output, AppError> {
    let mut session = Session::open(dump_dir)?;
    let keyword = args.keyword.as_deref().map(str::trim).unwrap_or("");

    let entries = {
        let mut site = hkwxy::site(&session.http, &mut session.cookies);
        phone::fetch_phones(&mut site, keyword).await?
    };

    session.finish()?;
    let data = PhoneListData::new(&entries, keyword);
    Output::new(&data, &data)
}

impl From<&PhoneListData> for Type {
    fn from(data: &PhoneListData) -> Self {
        if data.entries.is_empty() {
            let message = match data.keyword.as_deref() {
                Some(keyword) => format!("未查询到与「{keyword}」匹配的电话。"),
                None => "未查询到电话信息。".to_owned(),
            };
            return Hint::new(HintLevel::Info, message).into();
        }

        let title = match data.keyword.as_deref() {
            Some(keyword) => format!("全校电话 · {keyword} · 共 {} 条", data.entries.len()),
            None => format!("全校电话 · 共 {} 条", data.entries.len()),
        };
        let mut table = Table::new(title, ["单位名称", "电话"]).index(1);
        for entry in &data.entries {
            table.push_row([entry.unit_name.clone(), entry.telephone.clone()]);
        }
        table.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::output::{Render, Theme};

    fn sample_entries() -> Vec<PhoneEntry> {
        vec![PhoneEntry {
            unit_name: "示例单位".to_owned(),
            telephone: "0000-0000".to_owned(),
        }]
    }

    #[test]
    fn phone_json_is_semantic_and_human_contains_table() {
        let data = PhoneListData::new(&sample_entries(), "示例");
        let output = Output::new(&data, &data).expect("构造输出");

        assert_eq!(output.data()["keyword"], "示例");
        assert_eq!(output.data()["entries"][0]["unit_name"], "示例单位");
        assert_eq!(output.data()["entries"][0]["telephone"], "0000-0000");
        assert!(output.data().get("rows").is_none());

        let text = output.human().human(&Theme::NoColor, 100);
        assert!(text.contains("全校电话 · 示例 · 共 1 条"), "{text}");
        assert!(text.contains("单位名称"), "{text}");
        assert!(text.contains("示例单位"), "{text}");
        assert!(text.contains("0000-0000"), "{text}");
    }

    #[test]
    fn empty_phone_keeps_empty_array_and_shows_hint() {
        let data = PhoneListData::new(&[], "不存在");
        let output = Output::new(&data, &data).expect("构造输出");

        assert_eq!(output.data()["keyword"], "不存在");
        assert_eq!(output.data()["entries"], serde_json::json!([]));
        let text = output.human().human(&Theme::NoColor, 80);
        assert!(text.contains("未查询到与「不存在」匹配的电话"), "{text}");
    }
}
