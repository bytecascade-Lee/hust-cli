//! lost 命令处理

use std::path::Path;

use serde::Serialize;

use crate::app::format;
use crate::app::session::Session;
use crate::cli::lost::{LostArgs, LostCommand, LostStatusArg};
use crate::error::AppError;
use crate::output::{Hint, HintLevel, Output, Table, Type};
use crate::providers::hkwxy;
use crate::providers::lost::{self, LostItem, LostKind, LostPage, LostScope, LostStatus};

/// 单条失物招领记录
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LostItemData {
    pub kind: String,
    pub status: String,
    pub name: String,
    pub location: Option<String>,
    pub time: Option<String>,
    pub contact: Option<String>,
    pub remark: Option<String>,
}

impl From<&LostItem> for LostItemData {
    fn from(item: &LostItem) -> Self {
        Self {
            kind: kind_key(item.kind).to_owned(),
            status: status_key(item.status).to_owned(),
            name: item.name.clone(),
            location: item.location.clone(),
            time: item.time.map(|time| time.to_string()),
            contact: item.contact.clone(),
            remark: item.remark.clone(),
        }
    }
}

/// 失物招领分页
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LostListData {
    pub scope: String,
    pub keyword: Option<String>,
    pub page: u32,
    pub pages: u32,
    pub total: u32,
    pub items: Vec<LostItemData>,
}

impl LostListData {
    pub fn new(scope: &str, keyword: &str, page: &LostPage) -> Self {
        let keyword = keyword.trim();
        Self {
            scope: scope.to_owned(),
            keyword: (!keyword.is_empty()).then(|| keyword.to_owned()),
            page: page.page,
            pages: page.pages,
            total: page.total,
            items: page.items.iter().map(LostItemData::from).collect(),
        }
    }
}

pub async fn run(args: LostArgs, dump_dir: Option<&Path>) -> Result<Output, AppError> {
    if args.status.is_some() && matches!(args.command, Some(LostCommand::Mine)) {
        return Err(AppError::usage("--status 不能与 mine 一起使用")
            .with_hint("使用 `hust lost mine` 查询我发布的全部记录"));
    }

    let mut session = Session::open(dump_dir)?;
    let keyword = args.keyword.as_deref().map(str::trim).unwrap_or("");
    let status = match args.status.unwrap_or_default() {
        LostStatusArg::Active => LostStatus::Active,
        LostStatusArg::Closed => LostStatus::Closed,
    };
    let (scope, scope_key) = match args.command {
        Some(LostCommand::Found) => (LostScope::Found(status), "found"),
        Some(LostCommand::Mine) => (LostScope::Mine, "mine"),
        Some(LostCommand::Missing) | None => (LostScope::Missing(status), "missing"),
    };

    let page = {
        let mut site = hkwxy::site(&session.http, &mut session.cookies);
        lost::fetch_page(&mut site, scope, keyword, args.page, args.size).await?
    };

    session.finish()?;
    let data = LostListData::new(scope_key, keyword, &page);
    Output::new(&data, &data)
}

fn kind_key(kind: LostKind) -> &'static str {
    match kind {
        LostKind::Missing => "missing",
        LostKind::Found => "found",
    }
}

fn status_key(status: LostStatus) -> &'static str {
    match status {
        LostStatus::Active => "active",
        LostStatus::Closed => "closed",
    }
}

fn kind_label(kind: &str) -> &'static str {
    match kind {
        "found" => "招领",
        _ => "丢失",
    }
}

fn status_label(kind: &str, status: &str) -> &'static str {
    match (kind, status) {
        ("missing", "closed") => "已找到",
        ("missing", _) => "寻找中",
        ("found", "closed") => "已领走",
        _ => "招领中",
    }
}

fn item_row(item: &LostItemData, show_type: bool) -> Vec<String> {
    let mut row = Vec::with_capacity(7);
    if show_type {
        row.push(kind_label(&item.kind).to_owned());
    }
    row.push(item.name.clone());
    row.push(format::text_or_dash(item.location.as_deref()));
    row.push(
        item.time
            .as_deref()
            .map_or_else(|| "-".to_owned(), |time| time.replace('T', " ")),
    );
    row.push(status_label(&item.kind, &item.status).to_owned());
    row.push(format::text_or_dash(item.contact.as_deref()));
    row.push(format::text_or_dash(item.remark.as_deref()));
    row
}

impl From<&LostListData> for Type {
    fn from(data: &LostListData) -> Self {
        if data.items.is_empty() {
            return Hint::new(HintLevel::Info, "本页没有失物招领记录。").into();
        }

        let title_prefix = match data.scope.as_str() {
            "found" => "失物招领 · 招领",
            "mine" => "我的失物招领",
            _ => "失物招领 · 丢失",
        };
        let title = if data.pages > 0 {
            format!(
                "{title_prefix} · 第 {} / {} 页 · 共 {} 条",
                data.page, data.pages, data.total
            )
        } else {
            title_prefix.to_owned()
        };
        let show_type = data.scope == "mine";
        let headers: Vec<&str> = if show_type {
            vec!["类型", "物品", "地点", "时间", "状态", "联系方式", "备注"]
        } else {
            vec!["物品", "地点", "时间", "状态", "联系方式", "备注"]
        };
        let mut table = Table::new(title, headers).index(1);
        for item in &data.items {
            table.push_row(item_row(item, show_type));
        }
        table.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::output::{Render, Theme};
    use jiff::civil::DateTime;
    use std::str::FromStr;

    fn sample_item(kind: LostKind, status: LostStatus) -> LostItem {
        LostItem {
            kind,
            status,
            name: "示例物品".to_owned(),
            location: Some("示例地点".to_owned()),
            time: Some(DateTime::from_str("2001-01-01T00:00:00").expect("解析时间")),
            contact: Some("示例联系方式".to_owned()),
            remark: Some("示例备注".to_owned()),
        }
    }

    #[test]
    fn lost_json_is_semantic_and_human_formats_missing_table() {
        let page = LostPage {
            page: 1,
            pages: 2,
            total: 3,
            items: vec![sample_item(LostKind::Missing, LostStatus::Active)],
        };
        let data = LostListData::new("missing", "", &page);
        let output = Output::new(&data, &data).expect("构造输出");

        assert_eq!(output.data()["scope"], "missing");
        assert_eq!(output.data()["page"], 1);
        assert_eq!(output.data()["pages"], 2);
        assert_eq!(output.data()["total"], 3);
        assert_eq!(output.data()["items"][0]["kind"], "missing");
        assert_eq!(output.data()["items"][0]["status"], "active");
        assert_eq!(output.data()["items"][0]["time"], "2001-01-01T00:00:00");
        assert!(output.data().get("headers").is_none());

        let text = output.human().human(&Theme::NoColor, 140);
        assert!(
            text.contains("失物招领 · 丢失 · 第 1 / 2 页 · 共 3 条"),
            "{text}"
        );
        assert!(text.contains("示例物品"), "{text}");
        assert!(text.contains("寻找中"), "{text}");
        assert!(text.contains("2001-01-01 00:00:00"), "{text}");
    }

    #[test]
    fn lost_mine_human_includes_kind_and_status_labels() {
        let page = LostPage {
            page: 1,
            pages: 1,
            total: 2,
            items: vec![
                sample_item(LostKind::Missing, LostStatus::Closed),
                sample_item(LostKind::Found, LostStatus::Active),
            ],
        };
        let data = LostListData::new("mine", "示例", &page);
        let output = Output::new(&data, &data).expect("构造输出");
        assert_eq!(output.data()["scope"], "mine");
        assert_eq!(output.data()["keyword"], "示例");

        let text = output.human().human(&Theme::NoColor, 160);
        assert!(text.contains("类型"), "{text}");
        assert!(text.contains("丢失"), "{text}");
        assert!(text.contains("招领"), "{text}");
        assert!(text.contains("已找到"), "{text}");
        assert!(text.contains("招领中"), "{text}");
    }

    #[test]
    fn empty_lost_page_keeps_array_and_shows_hint() {
        let page = LostPage {
            page: 2,
            pages: 2,
            total: 0,
            items: Vec::new(),
        };
        let data = LostListData::new("missing", "", &page);
        let output = Output::new(&data, &data).expect("构造输出");
        assert_eq!(output.data()["items"], serde_json::json!([]));
        let text = output.human().human(&Theme::NoColor, 80);
        assert!(text.contains("本页没有失物招领记录"), "{text}");
    }
}
