//! register 命令处理

use std::path::Path;

use serde::Serialize;

use crate::app::format;
use crate::app::session::Session;
use crate::cli::register::RegisterArgs;
use crate::common::time;
use crate::error::AppError;
use crate::output::{Hint, HintLevel, Output, Table, Type};
use crate::providers::register::{self, Registration};

/// 学期注册记录
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RegistrationData {
    pub term: String,
    pub class_name: Option<String>,
    pub status: String,
    pub registered_at: Option<String>,
}

impl From<&Registration> for RegistrationData {
    fn from(item: &Registration) -> Self {
        Self {
            term: item.term.clone(),
            class_name: item.class_name.clone(),
            status: item.status.clone(),
            registered_at: item.registered_at.map(time::format_datetime),
        }
    }
}

/// 学期注册列表
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct RegistrationsData {
    pub registrations: Vec<RegistrationData>,
}

impl From<&[Registration]> for RegistrationsData {
    fn from(registrations: &[Registration]) -> Self {
        Self {
            registrations: registrations.iter().map(RegistrationData::from).collect(),
        }
    }
}

pub async fn run(_args: RegisterArgs, dump_dir: Option<&Path>) -> Result<Output, AppError> {
    let mut session = Session::open(dump_dir)?;

    let registrations = {
        let mut site = register::site(&session.http, &mut session.cookies);
        register::fetch_registrations(&mut site).await?
    };

    session.finish()?;
    let data = RegistrationsData::from(registrations.as_slice());
    Output::new(&data, &data)
}

impl From<&RegistrationsData> for Type {
    fn from(data: &RegistrationsData) -> Self {
        if data.registrations.is_empty() {
            return Hint::new(HintLevel::Info, "未查询到学期注册信息。").into();
        }

        let has_class = data
            .registrations
            .iter()
            .any(|item| item.class_name.is_some());
        let headers: Vec<&str> = if has_class {
            vec!["学期", "班级", "注册状态", "注册时间"]
        } else {
            vec!["学期", "注册状态", "注册时间"]
        };
        let mut table = Table::new("学期注册", headers).index(1);
        for item in &data.registrations {
            let mut row = vec![item.term.clone()];
            if has_class {
                row.push(format::text_or_dash(item.class_name.as_deref()));
            }
            row.push(item.status.clone());
            row.push(item.registered_at.clone().unwrap_or_else(|| "-".to_owned()));
            table.push_row(row);
        }
        table.into()
    }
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
    fn registration_json_is_semantic_and_human_contains_table() {
        let data = RegistrationsData::from(&[sample_registration()][..]);
        let output = Output::new(&data, &data).expect("构造输出");

        assert_eq!(output.data()["registrations"][0]["term"], "2001年秋季");
        assert_eq!(
            output.data()["registrations"][0]["class_name"],
            "示例专业200002班"
        );
        assert_eq!(output.data()["registrations"][0]["status"], "已注册");
        assert_eq!(
            output.data()["registrations"][0]["registered_at"],
            "2001-10-08 00:00:00"
        );
        assert!(output.data().get("headers").is_none());

        let text = output.human().human(&Theme::NoColor, 100);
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
        let data = RegistrationsData::from(&[item][..]);
        let output = Output::new(&data, &data).expect("构造输出");
        assert!(output.data()["registrations"][0]["class_name"].is_null());

        let text = output.human().human(&Theme::NoColor, 100);
        assert!(!text.contains("班级"), "{text}");
        assert!(text.contains("注册状态"), "{text}");
    }

    #[test]
    fn empty_registration_keeps_array_and_shows_hint() {
        let data = RegistrationsData::from(&[][..]);
        let output = Output::new(&data, &data).expect("构造输出");
        assert_eq!(output.data()["registrations"], serde_json::json!([]));

        let text = output.human().human(&Theme::NoColor, 80);
        assert!(text.contains("未查询到学期注册信息"), "{text}");
    }
}
