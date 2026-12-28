//! library 命令处理

use std::path::Path;

use jiff::civil::Date;

use crate::app::open_store;
use crate::auth::{session, store};
use crate::cli::library::{LibraryArgs, LibraryCommand};
use crate::error::AppError;
use crate::output::{Hint, HintLevel, Table, Type};
use crate::providers::library::{self, BorrowHistory, BorrowedBook, CurrentBorrowing};
use crate::state::http::HttpClient;

pub async fn run(args: LibraryArgs, dump_dir: Option<&Path>) -> Result<Type, AppError> {
    let credential_store = open_store();

    let Some(saved) = session::load(&credential_store).map_err(store::to_app_error)? else {
        return Err(AppError::auth_required("未登录").with_hint("运行 hust auth login"));
    };
    let original_cookies = saved.cookies.clone();
    let mut jar = saved.cookies;
    let client = HttpClient::with_dump_dir(dump_dir)?;

    let output = {
        let mut site = library::site(&client, &mut jar);
        match args.command {
            Some(LibraryCommand::History(history)) => {
                let history_data = library::fetch_history(&mut site, history.page).await?;
                history_table(&history_data, history.page)
            }
            Some(LibraryCommand::Current) | None => {
                let current = library::fetch_current(&mut site).await?;
                current_table(&current)
            }
        }
    };

    if jar != original_cookies {
        session::update_cookies(&credential_store, &jar).map_err(store::to_app_error)?;
    }

    Ok(output)
}

fn date_text(date: Option<Date>) -> String {
    date.map_or_else(|| "-".to_owned(), |date| date.to_string())
}

fn optional_text(value: &Option<String>) -> String {
    value.clone().unwrap_or_else(|| "-".to_owned())
}

fn current_row(book: &BorrowedBook) -> [String; 6] {
    [
        book.title.clone(),
        optional_text(&book.call_no),
        optional_text(&book.location),
        date_text(book.borrow_date),
        date_text(book.due_date),
        book.renew_count.to_string(),
    ]
}

fn history_row(book: &BorrowedBook) -> [String; 7] {
    [
        book.title.clone(),
        optional_text(&book.call_no),
        optional_text(&book.location),
        date_text(book.borrow_date),
        date_text(book.due_date),
        date_text(book.return_date),
        book.renew_count.to_string(),
    ]
}

fn current_table(current: &CurrentBorrowing) -> Type {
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

fn history_table(history: &BorrowHistory, page: u32) -> Type {
    if history.books.is_empty() {
        let message = if page > 1 {
            format!("第 {page} 页未查询到历史借阅记录。")
        } else {
            "未查询到历史借阅记录。".to_owned()
        };
        return Hint::new(HintLevel::Info, message).into();
    }

    let title = if page > 1 {
        format!("历史借阅 · 第 {page} 页 · 共 {} 条", history.books.len())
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
    fn formats_current_table() {
        let current = CurrentBorrowing {
            books: vec![sample_book()],
            borrow_limit: Some(20),
        };
        let text = current_table(&current).human(&Theme::NoColor, 140);
        assert!(text.contains("当前借阅 · 1 册 / 上限 20 册"), "{text}");
        assert!(text.contains("示例图书"), "{text}");
        assert!(text.contains("2001-12-27"), "{text}");
        assert!(text.contains("2002-03-02"), "{text}");
    }

    #[test]
    fn formats_history_table() {
        let history = BorrowHistory {
            books: vec![sample_book()],
        };
        let text = history_table(&history, 2).human(&Theme::NoColor, 140);
        assert!(text.contains("历史借阅 · 第 2 页 · 共 1 条"), "{text}");
        assert!(text.contains("归还日期"), "{text}");
        assert!(text.contains("-"), "{text}");
    }

    #[test]
    fn formats_empty_lists_as_hints() {
        let empty_current = CurrentBorrowing {
            books: Vec::new(),
            borrow_limit: None,
        };
        let current = current_table(&empty_current).human(&Theme::NoColor, 80);
        assert!(current.contains("当前没有借阅中的图书"), "{current}");

        let empty_history = BorrowHistory { books: Vec::new() };
        let history = history_table(&empty_history, 2).human(&Theme::NoColor, 80);
        assert!(history.contains("第 2 页未查询到历史借阅记录"), "{history}");
    }
}
