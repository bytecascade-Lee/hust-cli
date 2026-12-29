//! homework 命令处理

use std::path::Path;

use serde::Serialize;

use crate::app::session::Session;
use crate::cli::homework::HomeworkArgs;
use crate::error::AppError;
use crate::output::{Hint, HintLevel, Output, Table, Type};
use crate::providers::smartcourse::{self, Homework, HomeworkPage};

/// 单条作业
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HomeworkData {
    pub title: String,
    pub course: String,
    pub status: String,
    pub time: Option<String>,
    pub url: String,
}

impl From<&Homework> for HomeworkData {
    fn from(item: &Homework) -> Self {
        Self {
            title: item.title.clone(),
            course: item.course.clone(),
            status: item.status.clone(),
            time: item.time.clone(),
            url: item.url.clone(),
        }
    }
}

/// 作业列表
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HomeworkListData {
    pub requested_page: Option<u32>,
    pub total_pages: u32,
    pub items: Vec<HomeworkData>,
}

impl HomeworkListData {
    pub fn new(pages: &[HomeworkPage], requested_page: Option<u32>) -> Self {
        Self {
            requested_page,
            total_pages: pages.first().map_or(0, |page| page.total_pages),
            items: pages
                .iter()
                .flat_map(|page| page.items.iter().map(HomeworkData::from))
                .collect(),
        }
    }
}

pub async fn run(args: HomeworkArgs, dump_dir: Option<&Path>) -> Result<Output, AppError> {
    let mut session = Session::open(dump_dir)?;

    let pages = {
        let mut site = smartcourse::site(&session.http, &mut session.cookies);
        match args.page {
            Some(page) => vec![smartcourse::fetch_page(&mut site, page).await?],
            None => smartcourse::fetch_all_pages(&mut site).await?,
        }
    };

    session.finish()?;
    let data = HomeworkListData::new(&pages, args.page);
    Output::new(&data, &data)
}

impl From<&HomeworkListData> for Type {
    fn from(data: &HomeworkListData) -> Self {
        if data.items.is_empty() {
            return match data.requested_page {
                Some(page) => {
                    Hint::new(HintLevel::Info, format!("第 {page} 页未查询到作业。")).into()
                }
                None => Hint::new(HintLevel::Info, "未查询到作业。").into(),
            };
        }

        let title = match data.requested_page {
            Some(page) => format!(
                "作业列表 · 第 {page}/{} 页 · 共 {} 项",
                data.total_pages,
                data.items.len()
            ),
            None => {
                if data.total_pages > 1 {
                    format!(
                        "作业列表 · 共 {} 页 · 共 {} 项",
                        data.total_pages,
                        data.items.len()
                    )
                } else {
                    format!("作业列表 · 共 {} 项", data.items.len())
                }
            }
        };

        let mut table = Table::new(title, ["课程", "作业", "状态", "时间"]).index(1);
        for item in &data.items {
            table.push_row([
                item.course.clone(),
                item.title.clone(),
                item.status.clone(),
                item.time.clone().unwrap_or_else(|| "-".to_owned()),
            ]);
        }
        table.into()
    }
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
    fn homework_json_is_semantic_and_human_contains_table() {
        let page = sample_page();
        let mut second = sample_page();
        second.page = 2;
        second.items[0].title = "第二章作业".to_owned();

        let data = HomeworkListData::new(&[page.clone(), second], None);
        let output = Output::new(&data, &data).expect("构造输出");

        assert_eq!(output.data()["requested_page"], serde_json::Value::Null);
        assert_eq!(output.data()["total_pages"], 2);
        assert_eq!(output.data()["items"][0]["title"], "第一章作业");
        assert_eq!(output.data()["items"][0]["course"], "《示例课程》");
        assert_eq!(output.data()["items"][0]["status"], "未提交");
        assert_eq!(
            output.data()["items"][0]["url"],
            "https://example.invalid/work/1"
        );
        assert_eq!(output.data()["items"][1]["title"], "第二章作业");

        let text = output.human().human(&Theme::NoColor, 100);
        assert!(text.contains("作业列表 · 共 2 页 · 共 2 项"), "{text}");
        assert!(text.contains("《示例课程》"), "{text}");
        assert!(text.contains("第一章作业"), "{text}");
        assert!(text.contains("未提交"), "{text}");
        assert!(text.contains("剩余10小时30分钟"), "{text}");

        let single_data = HomeworkListData::new(&[page], Some(1));
        let single = Output::new(&single_data, &single_data).expect("构造输出");
        assert_eq!(single.data()["requested_page"], 1);
        let text = single.human().human(&Theme::NoColor, 100);
        assert!(text.contains("第 1/2 页"), "{text}");
    }

    #[test]
    fn empty_homework_keeps_array_and_shows_hint() {
        let empty = HomeworkPage {
            page: 1,
            total_pages: 1,
            items: Vec::new(),
        };
        let data = HomeworkListData::new(&[empty], None);
        let output = Output::new(&data, &data).expect("构造输出");
        assert_eq!(output.data()["items"], serde_json::json!([]));
        let text = output.human().human(&Theme::NoColor, 80);
        assert!(text.contains("未查询到作业"), "{text}");
    }
}
