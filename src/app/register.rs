//! register 命令处理

use std::path::Path;

use crate::app::open_store;
use crate::auth::{session, store};
use crate::cli::register::RegisterArgs;
use crate::error::AppError;
use crate::output::{Hint, HintLevel, Table, Type};
use crate::providers::register::{self, Registration};
use crate::state::http::HttpClient;

pub async fn run(_args: RegisterArgs, dump_dir: Option<&Path>) -> Result<Type, AppError> {
    let credential_store = open_store();

    let Some(saved) = session::load(&credential_store).map_err(store::to_app_error)? else {
        return Err(AppError::auth_required("未登录").with_hint("运行 hust auth login"));
    };
    let original_cookies = saved.cookies.clone();
    let mut jar = saved.cookies;
    let client = HttpClient::with_dump_dir(dump_dir)?;

    let registrations = {
        let mut site = register::site(&client, &mut jar);
        register::fetch_registrations(&mut site).await?
    };

    if jar != original_cookies {
        session::update_cookies(&credential_store, &jar).map_err(store::to_app_error)?;
    }

    Ok(registration_table(&registrations))
}

fn format_time(time: jiff::civil::DateTime) -> String {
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

fn registration_table(registrations: &[Registration]) -> Type {
    if registrations.is_empty() {
        return Hint::new(HintLevel::Info, "未查询到学期注册信息。").into();
    }

    let has_class = registrations.iter().any(|item| item.class_name.is_some());
    let headers: Vec<&str> = if has_class {
        vec!["学期", "班级", "注册状态", "注册时间"]
    } else {
        vec!["学期", "注册状态", "注册时间"]
    };
    let mut table = Table::new("学期注册", headers).index(1);
    for item in registrations {
        let mut row = vec![item.term.clone()];
        if has_class {
            row.push(item.class_name.clone().unwrap_or_else(|| "-".to_owned()));
        }
        row.push(item.status.clone());
        row.push(
            item.registered_at
                .map_or_else(|| "-".to_owned(), format_time),
        );
        table.push_row(row);
    }
    table.into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::output::{Render, Theme};
    use std::str::FromStr;

    fn sample_registration() -> Registration {
        Registration {
            term: "2001年秋季".to_owned(),
            class_name: Some("示例专业200002班".to_owned()),
            status: "已注册".to_owned(),
            registered_at: Some(
                jiff::civil::DateTime::from_str("2001-10-08T00:00:00").expect("解析注册时间"),
            ),
        }
    }

    #[test]
    fn formats_registration_table() {
        let text = registration_table(&[sample_registration()]).human(&Theme::NoColor, 100);
        assert!(text.contains("学期注册"), "{text}");
        assert!(text.contains("2001年秋季"), "{text}");
        assert!(text.contains("示例专业200002班"), "{text}");
        assert!(text.contains("已注册"), "{text}");
        assert!(text.contains("2001-10-08 00:00:00"), "{text}");
    }

    #[test]
    fn omits_class_column_when_no_class_data() {
        let mut item = sample_registration();
        item.class_name = None;
        let text = registration_table(&[item]).human(&Theme::NoColor, 100);
        assert!(!text.contains("班级"), "{text}");
        assert!(text.contains("注册状态"), "{text}");
    }

    #[test]
    fn formats_empty_registration_as_hint() {
        let text = registration_table(&[]).human(&Theme::NoColor, 80);
        assert!(text.contains("未查询到学期注册信息"), "{text}");
    }
}
