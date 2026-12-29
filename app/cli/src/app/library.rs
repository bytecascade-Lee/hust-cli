//! library 命令处理

use std::path::Path;

use jiff::civil::Date;
use serde::Serialize;

use crate::app::format;
use crate::app::session::Session;
use crate::cli::library::{LibraryArgs, LibraryCommand};
use crate::common::time::optional_civil_date;
use crate::error::AppError;
use crate::output::{Hint, HintLevel, Output, Table, Type};
use crate::providers::library::{self, BorrowHistory, BorrowedBook, CurrentBorrowing};

/// 单条借阅记录
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BorrowedBookData {
    pub title: String,
    pub call_no: Option<String>,
    pub location: Option<String>,
    #[serde(with = "optional_civil_date")]
    pub borrow_date: Option<Date>,
    #[serde(with = "optional_civil_date")]
    pub due_date: Option<Date>,
    #[serde(with = "optional_civil_date")]
    pub return_date: Option<Date>,
    pub renew_count: u32,
}

impl From<&BorrowedBook> for BorrowedBookData {
    fn from(book: &BorrowedBook) -> Self {
        Self {
            title: book.title.clone(),
            call_no: book.call_no.clone(),
            location: book.location.clone(),
            borrow_date: book.borrow_date,
            due_date: book.due_date,
            return_date: book.return_date,
            renew_count: book.renew_count,
        }
    }
}

/// 当前借阅
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CurrentBorrowingData {
    pub borrow_limit: Option<u32>,
    pub books: Vec<BorrowedBookData>,
}

impl From<&CurrentBorrowing> for CurrentBorrowingData {
    fn from(current: &CurrentBorrowing) -> Self {
        Self {
            borrow_limit: current.borrow_limit,
            books: current.books.iter().map(BorrowedBookData::from).collect(),
        }
    }
}

/// 历史借阅
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BorrowHistoryData {
    pub page: u32,
    pub books: Vec<BorrowedBookData>,
}

impl BorrowHistoryData {
    pub fn new(history: &BorrowHistory, page: u32) -> Self {
        Self {
            page,
            books: history.books.iter().map(BorrowedBookData::from).collect(),
        }
    }
}

pub async fn run(args: LibraryArgs, dump_dir: Option<&Path>) -> Result<Output, AppError> {
    let mut session = Session::open(dump_dir)?;

    let output = {
        let mut site = library::site(&session.http, &mut session.cookies);
        match args.command {
            Some(LibraryCommand::History(history)) => {
                let data = library::fetch_history(&mut site, history.page).await?;
                let data = BorrowHistoryData::new(&data, history.page);
                Output::new(&data, &data)?
            }
            Some(LibraryCommand::Current) | None => {
                let current = library::fetch_current(&mut site).await?;
                let data = CurrentBorrowingData::from(&current);
                Output::new(&data, &data)?
            }
        }
    };

    session.finish()?;
    Ok(output)
}

fn date_text(date: Option<Date>) -> String {
    date.map_or_else(|| "-".to_owned(), |date| date.to_string())
}

fn current_row(book: &BorrowedBookData) -> [String; 6] {
    [
        book.title.clone(),
        format::text_or_dash(book.call_no.as_deref()),
        format::text_or_dash(book.location.as_deref()),
        date_text(book.borrow_date),
        date_text(book.due_date),
        book.renew_count.to_string(),
    ]
}

fn history_row(book: &BorrowedBookData) -> [String; 7] {
    [
        book.title.clone(),
        format::text_or_dash(book.call_no.as_deref()),
        format::text_or_dash(book.location.as_deref()),
        date_text(book.borrow_date),
        date_text(book.due_date),
        date_text(book.return_date),
        book.renew_count.to_string(),
    ]
}

impl From<&CurrentBorrowingData> for Type {
    fn from(current: &CurrentBorrowingData) -> Self {
        if current.books.is_empty() {
            return Hint::new(HintLevel::Info, "当前没有借阅中的图书。").into();
        }

        let title = match current.borrow_limit {
            Some(limit) => format!("当前借阅 · {} 册 / 上限 {} 册", current.books.len(), limit),
            None => format!("当前借阅 · {} 册", current.books.len()),
        };
        let mut table = Table::new(
            title,
            [
                "题名",
                "索书号",
                "馆藏地",
                "借出日期",
                "应还日期",
                "续借次数",
            ],
        )
        .index(1);
        for book in &current.books {
            table.push_row(current_row(book));
        }
        table.into()
    }
}

impl From<&BorrowHistoryData> for Type {
    fn from(history: &BorrowHistoryData) -> Self {
        if history.books.is_empty() {
            let message = if history.page > 1 {
                format!("第 {} 页未查询到历史借阅记录。", history.page)
            } else {
                "未查询到历史借阅记录。".to_owned()
            };
            return Hint::new(HintLevel::Info, message).into();
        }

        let title = if history.page > 1 {
            format!(
                "历史借阅 · 第 {} 页 · 共 {} 条",
                history.page,
                history.books.len()
            )
        } else {
            format!("历史借阅 · 共 {} 条", history.books.len())
        };
        let mut table = Table::new(
            title,
            [
                "题名",
                "索书号",
                "馆藏地",
                "借出日期",
                "应还日期",
                "归还日期",
                "续借次数",
            ],
        )
        .index(1);
        for book in &history.books {
            table.push_row(history_row(book));
        }
        table.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::output::{Render, Theme};
    use std::str::FromStr;

    fn sample_book() -> BorrowedBook {
        BorrowedBook {
            title: "示例图书".to_owned(),
            call_no: Some("TP1 1".to_owned()),
            location: Some("示例馆".to_owned()),
            borrow_date: Some(Date::from_str("2001-12-27").expect("解析借出日期")),
            due_date: Some(Date::from_str("2002-03-02").expect("解析应还日期")),
            return_date: None,
            renew_count: 0,
        }
    }

    #[test]
    fn current_json_is_semantic_and_human_formats_table() {
        let current = CurrentBorrowing {
            books: vec![sample_book()],
            borrow_limit: Some(20),
        };
        let data = CurrentBorrowingData::from(&current);
        let output = Output::new(&data, &data).expect("构造输出");

        assert_eq!(output.data()["borrow_limit"], 20);
        assert_eq!(output.data()["books"][0]["title"], "示例图书");
        assert_eq!(output.data()["books"][0]["borrow_date"], "2001-12-27");
        assert_eq!(
            output.data()["books"][0]["return_date"],
            serde_json::Value::Null
        );
        assert!(output.data().get("headers").is_none());

        let text = output.human().human(&Theme::NoColor, 140);
        assert!(text.contains("当前借阅 · 1 册 / 上限 20 册"), "{text}");
        assert!(text.contains("示例图书"), "{text}");
        assert!(text.contains("2001-12-27"), "{text}");
        assert!(text.contains("2002-03-02"), "{text}");
    }

    #[test]
    fn history_json_keeps_page_and_dates() {
        let history = BorrowHistory {
            books: vec![sample_book()],
        };
        let data = BorrowHistoryData::new(&history, 2);
        let output = Output::new(&data, &data).expect("构造输出");

        assert_eq!(output.data()["page"], 2);
        assert_eq!(output.data()["books"][0]["call_no"], "TP1 1");
        assert_eq!(output.data()["books"][0]["due_date"], "2002-03-02");
        assert!(output.data().get("rows").is_none());

        let text = output.human().human(&Theme::NoColor, 140);
        assert!(text.contains("历史借阅 · 第 2 页 · 共 1 条"), "{text}");
        assert!(text.contains("归还日期"), "{text}");
        assert!(text.contains("-"), "{text}");
    }

    #[test]
    fn empty_lists_keep_arrays_and_show_hints() {
        let empty_current = CurrentBorrowing {
            books: Vec::new(),
            borrow_limit: None,
        };
        let current_data = CurrentBorrowingData::from(&empty_current);
        let current = Output::new(&current_data, &current_data).expect("构造输出");
        assert_eq!(current.data()["books"], serde_json::json!([]));
        let text = current.human().human(&Theme::NoColor, 80);
        assert!(text.contains("当前没有借阅中的图书"), "{text}");

        let empty_history = BorrowHistory { books: Vec::new() };
        let history_data = BorrowHistoryData::new(&empty_history, 2);
        let history = Output::new(&history_data, &history_data).expect("构造输出");
        assert_eq!(history.data()["books"], serde_json::json!([]));
        let text = history.human().human(&Theme::NoColor, 80);
        assert!(text.contains("第 2 页未查询到历史借阅记录"), "{text}");
    }
}
