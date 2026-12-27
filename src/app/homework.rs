//! homework 命令处理

use std::path::Path;

use crate::app::open_store;
use crate::auth::{session, store};
use crate::cli::homework::HomeworkArgs;
use crate::error::AppError;
use crate::output::{Hint, HintLevel, Table, Type};
use crate::providers::smartcourse::{self, Homework, HomeworkPage};
use crate::state::http::HttpClient;

pub async fn run(args: HomeworkArgs, dump_dir: Option<&Path>) -> Result<Type, AppError> {
    let credential_store = open_store();

    let Some(saved) = session::load(&credential_store).map_err(store::to_app_error)? else {
        return Err(AppError::auth_required("未登录").with_hint("运行 hust auth login"));
    };
    let original_cookies = saved.cookies.clone();
    let mut jar = saved.cookies;
    let client = HttpClient::with_dump_dir(dump_dir)?;

    let pages = {
        let mut site = smartcourse::site(&client, &mut jar);
        match args.page {
            Some(page) => vec![smartcourse::fetch_page(&mut site, page).await?],
            None => smartcourse::fetch_all_pages(&mut site).await?,
        }
    };

    if jar != original_cookies {
        session::update_cookies(&credential_store, &jar).map_err(store::to_app_error)?;
    }

    Ok(homework_table(&pages, args.page))
}

fn homework_table(pages: &[HomeworkPage], requested_page: Option<u32>) -> Type {
    let items: Vec<&Homework> = pages.iter().flat_map(|page| page.items.iter()).collect();
    if items.is_empty() {
        return match requested_page {
            Some(page) => Hint::new(HintLevel::Info, format!("第 {page} 页未查询到作业。")).into(),
            None => Hint::new(HintLevel::Info, "未查询到作业。").into(),
        };
    }

    let title = match (requested_page, pages.first()) {
        (Some(page), Some(info)) => format!(
            "作业列表 · 第 {page}/{total} 页 · 共 {count} 项",
            total = info.total_pages,
            count = items.len()
        ),
        _ => {
            let page_count = pages.len();
            if page_count > 1 {
                format!("作业列表 · 共 {} 页 · 共 {} 项", page_count, items.len())
            } else {
                format!("作业列表 · 共 {} 项", items.len())
            }
        }
    };

    let mut table = Table::new(title, ["课程", "作业", "状态", "时间"]).index(1);
    for item in items {
        table.push_row([
            item.course.clone(),
            item.title.clone(),
            item.status.clone(),
            item.time.clone().unwrap_or_else(|| "-".to_owned()),
        ]);
    }
    table.into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::output::{Render, Theme};

    fn sample_page() -> HomeworkPage {
        HomeworkPage {
            page: 1,
            total_pages: 2,
            items: vec![Homework {
                title: "第一章作业".to_owned(),
                course: "《示例课程》".to_owned(),
                status: "未提交".to_owned(),
                time: Some("剩余10小时30分钟".to_owned()),
                url: "https://example.invalid/work/1".to_owned(),
            }],
        }
    }

    #[test]
    fn formats_homework_table() {
        let page = sample_page();
        let mut second = sample_page();
        second.page = 2;
        second.items[0].title = "第二章作业".to_owned();

        let text = homework_table(&[page.clone(), second], None).human(&Theme::NoColor, 100);
        assert!(text.contains("作业列表 · 共 2 页 · 共 2 项"), "{text}");
        assert!(text.contains("《示例课程》"), "{text}");
        assert!(text.contains("第一章作业"), "{text}");
        assert!(text.contains("未提交"), "{text}");
        assert!(text.contains("剩余10小时30分钟"), "{text}");

        let single = homework_table(&[page], Some(1)).human(&Theme::NoColor, 100);
        assert!(single.contains("第 1/2 页"), "{single}");
    }

    #[test]
    fn formats_empty_homework_as_hint() {
        let empty = HomeworkPage {
            page: 1,
            total_pages: 1,
            items: Vec::new(),
        };
        let text = homework_table(&[empty], None).human(&Theme::NoColor, 80);
        assert!(text.contains("未查询到作业"), "{text}");
    }
}
