//! lost 命令处理

use std::path::Path;

use jiff::civil::DateTime;

use crate::app::open_store;
use crate::auth::{session, store};
use crate::cli::lost::{LostArgs, LostCommand, LostStatusArg};
use crate::error::AppError;
use crate::output::{Hint, HintLevel, Table, Type};
use crate::providers::hkwxy;
use crate::providers::lost::{self, LostItem, LostKind, LostPage, LostScope, LostStatus};
use crate::state::http::HttpClient;

pub async fn run(args: LostArgs, dump_dir: Option<&Path>) -> Result<Type, AppError> {
    let credential_store = open_store();

    let Some(saved) = session::load(&credential_store).map_err(store::to_app_error)? else {
        return Err(AppError::auth_required("未登录").with_hint("运行 hust auth login"));
    };
    let original_cookies = saved.cookies.clone();
    let mut jar = saved.cookies;
    let client = HttpClient::with_dump_dir(dump_dir)?;
    let keyword = args.keyword.as_deref().map(str::trim).unwrap_or("");
    let status = match args.status {
        LostStatusArg::Active => LostStatus::Active,
        LostStatusArg::Closed => LostStatus::Closed,
    };
    let (scope, title_prefix, show_type) = match args.command {
        Some(LostCommand::Found) => (LostScope::Found(status), "失物招领 · 招领", false),
        Some(LostCommand::Mine) => (LostScope::Mine, "我的失物招领", true),
        Some(LostCommand::Missing) | None => (LostScope::Missing(status), "失物招领 · 丢失", false),
    };

    let page = {
        let mut site = hkwxy::site(&client, &mut jar);
        lost::fetch_page(&mut site, scope, keyword, args.page, args.size).await?
    };

    if jar != original_cookies {
        session::update_cookies(&credential_store, &jar).map_err(store::to_app_error)?;
    }

    Ok(page_table(&page, title_prefix, show_type))
}

fn format_time(time: DateTime) -> String {
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        time.year(),
        time.month(),
        time.day(),
        time.hour(),
        time.minute(),
        time.second()
    )
}

fn optional_text(value: &Option<String>) -> String {
    value.clone().unwrap_or_else(|| "-".to_owned())
}

fn kind_label(kind: LostKind) -> &'static str {
    match kind {
        LostKind::Missing => "丢失",
        LostKind::Found => "招领",
    }
}

fn status_label(kind: LostKind, status: LostStatus) -> &'static str {
    match (kind, status) {
        (LostKind::Missing, LostStatus::Active) => "寻找中",
        (LostKind::Missing, LostStatus::Closed) => "已找到",
        (LostKind::Found, LostStatus::Active) => "招领中",
        (LostKind::Found, LostStatus::Closed) => "已领走",
    }
}

fn item_row(item: &LostItem, show_type: bool) -> Vec<String> {
    let mut row = Vec::with_capacity(7);
    if show_type {
        row.push(kind_label(item.kind).to_owned());
    }
    row.push(item.name.clone());
    row.push(optional_text(&item.location));
    row.push(item.time.map_or_else(|| "-".to_owned(), format_time));
    row.push(status_label(item.kind, item.status).to_owned());
    row.push(optional_text(&item.contact));
    row.push(optional_text(&item.remark));
    row
}

fn page_table(page: &LostPage, title_prefix: &str, show_type: bool) -> Type {
    if page.items.is_empty() {
        return Hint::new(HintLevel::Info, "本页没有失物招领记录。").into();
    }

    let title = if page.pages > 0 {
        format!(
            "{title_prefix} · 第 {} / {} 页 · 共 {} 条",
            page.page, page.pages, page.total
        )
    } else {
        title_prefix.to_owned()
    };
    let headers: Vec<&str> = if show_type {
        vec!["类型", "物品", "地点", "时间", "状态", "联系方式", "备注"]
    } else {
        vec!["物品", "地点", "时间", "状态", "联系方式", "备注"]
    };
    let mut table = Table::new(title, headers).index(1);
    for item in &page.items {
        table.push_row(item_row(item, show_type));
    }
    table.into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::output::{Render, Theme};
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
    fn formats_missing_table() {
        let page = LostPage {
            page: 1,
            pages: 2,
            total: 3,
            items: vec![sample_item(LostKind::Missing, LostStatus::Active)],
        };
        let text = page_table(&page, "失物招领 · 丢失", false).human(&Theme::NoColor, 140);
        assert!(
            text.contains("失物招领 · 丢失 · 第 1 / 2 页 · 共 3 条"),
            "{text}"
        );
        assert!(text.contains("示例物品"), "{text}");
        assert!(text.contains("寻找中"), "{text}");
        assert!(text.contains("2001-01-01 00:00:00"), "{text}");
    }

    #[test]
    fn formats_mine_table_with_kind_and_status_labels() {
        let page = LostPage {
            page: 1,
            pages: 1,
            total: 2,
            items: vec![
                sample_item(LostKind::Missing, LostStatus::Closed),
                sample_item(LostKind::Found, LostStatus::Active),
            ],
        };
        let text = page_table(&page, "我的失物招领", true).human(&Theme::NoColor, 160);
        assert!(text.contains("类型"), "{text}");
        assert!(text.contains("丢失"), "{text}");
        assert!(text.contains("招领"), "{text}");
        assert!(text.contains("已找到"), "{text}");
        assert!(text.contains("招领中"), "{text}");
    }

    #[test]
    fn formats_empty_page_as_hint() {
        let page = LostPage {
            page: 2,
            pages: 2,
            total: 0,
            items: Vec::new(),
        };
        let text = page_table(&page, "失物招领 · 丢失", false).human(&Theme::NoColor, 80);
        assert!(text.contains("本页没有失物招领记录"), "{text}");
    }
}
