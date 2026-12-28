//! sport 命令处理

use std::path::Path;

use crate::app::open_store;
use crate::auth::{session, store};
use crate::cli::sport::{SportArgs, SportCommand};
use crate::error::AppError;
use crate::output::{Table, Type};
use crate::providers::petyxy::{self, SportItem, SportReport};
use crate::state::http::HttpClient;

pub async fn run(args: SportArgs, dump_dir: Option<&Path>) -> Result<Type, AppError> {
    let credential_store = open_store();

    let Some(saved) = session::load(&credential_store).map_err(store::to_app_error)? else {
        return Err(AppError::auth_required("未登录").with_hint("运行 hust auth login"));
    };
    let original_cookies = saved.cookies.clone();
    let mut jar = saved.cookies;
    let client = HttpClient::with_dump_dir(dump_dir)?;

    let output = {
        let mut site = petyxy::site(&client, &mut jar);
        let report = petyxy::fetch_report(&mut site, args.semester.as_ref()).await?;
        drop(site);
        match args.command {
            Some(SportCommand::Semesters) => semesters_table(&report),
            None => report_table(&report),
        }
    };

    if jar != original_cookies {
        session::update_cookies(&credential_store, &jar).map_err(store::to_app_error)?;
    }

    Ok(output)
}

fn display_optional(value: &Option<String>) -> String {
    value
        .as_deref()
        .filter(|text| !text.is_empty())
        .unwrap_or("-")
        .to_owned()
}

fn item_row(item: &SportItem) -> [String; 4] {
    [
        item.name.clone(),
        if item.value.is_empty() {
            "-".to_owned()
        } else {
            item.value.clone()
        },
        display_optional(&item.score),
        display_optional(&item.rating),
    ]
}

fn report_title(report: &SportReport) -> String {
    let mut title = format!("体测成绩 · {}", report.semester_name);
    if let Some(status) = report.status.as_deref().filter(|text| !text.is_empty()) {
        title.push_str(&format!(" · 体测状态 {status}"));
    }
    if let Some(total) = report.total.as_deref().filter(|text| !text.is_empty()) {
        title.push_str(&format!(" · 总分 {total}"));
    }
    title
}

fn report_table(report: &SportReport) -> Type {
    let mut table = Table::new(report_title(report), ["项目", "结果", "得分", "等级"]).index(1);
    for item in &report.items {
        table.push_row(item_row(item));
    }
    table.into()
}

fn semesters_table(report: &SportReport) -> Type {
    let mut table = Table::new("体测学期", ["学期", "编号", "状态"]).index(1);
    for semester in &report.semesters {
        let current = report
            .semester_id
            .as_ref()
            .is_some_and(|current| current == &semester.id);
        table.push_row([
            semester.name.clone(),
            semester.id.to_string(),
            if current { "当前" } else { "-" }.to_owned(),
        ]);
    }
    table.into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::petyxy::SportSemester;

    fn sample_report() -> SportReport {
        SportReport {
            semester_id: Some("2001".parse().expect("解析学期编号")),
            semester_name: "2001-2002学年第一学期".to_owned(),
            semesters: vec![
                SportSemester {
                    id: "2001".parse().expect("解析学期编号"),
                    name: "2001-2002学年第一学期".to_owned(),
                },
                SportSemester {
                    id: "20002".parse().expect("解析学期编号"),
                    name: "2000-2001学年第二学期".to_owned(),
                },
            ],
            status: Some("缺项".to_owned()),
            total: Some("78.5".to_owned()),
            items: vec![
                SportItem {
                    name: "身高".to_owned(),
                    value: "170.0 cm".to_owned(),
                    score: None,
                    rating: None,
                },
                SportItem {
                    name: "BMI".to_owned(),
                    value: "20.8".to_owned(),
                    score: Some("100".to_owned()),
                    rating: Some("正常".to_owned()),
                },
                SportItem {
                    name: "视力".to_owned(),
                    value: "5.0/5.0".to_owned(),
                    score: None,
                    rating: None,
                },
            ],
        }
    }

    #[test]
    fn report_table_contains_columns_and_rows() {
        let result = report_table(&sample_report());
        let Type::Table(table) = result else {
            panic!("应为表格输出");
        };
        assert_eq!(
            table.title,
            "体测成绩 · 2001-2002学年第一学期 · 体测状态 缺项 · 总分 78.5"
        );
        assert_eq!(table.headers, ["项目", "结果", "得分", "等级"]);
        assert_eq!(table.index, Some(1));
        assert_eq!(table.rows[0], ["身高", "170.0 cm", "-", "-"]);
        assert_eq!(table.rows[1], ["BMI", "20.8", "100", "正常"]);
        assert_eq!(table.rows[2], ["视力", "5.0/5.0", "-", "-"]);
    }

    #[test]
    fn semesters_table_marks_current_semester() {
        let result = semesters_table(&sample_report());
        let Type::Table(table) = result else {
            panic!("应为表格输出");
        };
        assert_eq!(table.headers, ["学期", "编号", "状态"]);
        assert_eq!(table.rows[0], ["2001-2002学年第一学期", "2001", "当前"]);
        assert_eq!(table.rows[1], ["2000-2001学年第二学期", "20002", "-"]);
    }
}
