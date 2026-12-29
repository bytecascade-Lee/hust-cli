//! sport 命令处理

use std::path::Path;

use serde::Serialize;

use crate::app::format;
use crate::app::session::Session;
use crate::cli::sport::{SportArgs, SportCommand};
use crate::error::AppError;
use crate::output::{Output, Table, Type};
use crate::providers::petyxy::{self, SportItem, SportReport, SportSemester};

/// 单项体测结果
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SportItemData {
    pub name: String,
    pub value: String,
    pub score: Option<String>,
    pub rating: Option<String>,
}

impl From<&SportItem> for SportItemData {
    fn from(item: &SportItem) -> Self {
        Self {
            name: item.name.clone(),
            value: item.value.clone(),
            score: item.score.clone(),
            rating: item.rating.clone(),
        }
    }
}

/// 体测成绩
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SportReportData {
    pub semester_id: Option<String>,
    pub semester_name: String,
    pub status: Option<String>,
    pub total: Option<String>,
    pub items: Vec<SportItemData>,
}

impl From<&SportReport> for SportReportData {
    fn from(report: &SportReport) -> Self {
        Self {
            semester_id: report.semester_id.as_ref().map(ToString::to_string),
            semester_name: report.semester_name.clone(),
            status: report.status.clone(),
            total: report.total.clone(),
            items: report.items.iter().map(SportItemData::from).collect(),
        }
    }
}

/// 可选体测学期
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SportSemesterData {
    pub id: String,
    pub name: String,
}

impl From<&SportSemester> for SportSemesterData {
    fn from(semester: &SportSemester) -> Self {
        Self {
            id: semester.id.to_string(),
            name: semester.name.clone(),
        }
    }
}

/// 体测学期列表
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SportSemestersData {
    pub current_semester_id: Option<String>,
    pub semesters: Vec<SportSemesterData>,
}

impl From<&SportReport> for SportSemestersData {
    fn from(report: &SportReport) -> Self {
        Self {
            current_semester_id: report.semester_id.as_ref().map(ToString::to_string),
            semesters: report
                .semesters
                .iter()
                .map(SportSemesterData::from)
                .collect(),
        }
    }
}

pub async fn run(args: SportArgs, dump_dir: Option<&Path>) -> Result<Output, AppError> {
    let mut session = Session::open(dump_dir)?;

    let output = {
        let mut site = petyxy::site(&session.http, &mut session.cookies);
        let report = petyxy::fetch_report(&mut site, args.semester.as_ref()).await?;
        drop(site);
        match args.command {
            Some(SportCommand::Semesters) => {
                let data = SportSemestersData::from(&report);
                Output::new(&data, &data)?
            }
            None => {
                let data = SportReportData::from(&report);
                Output::new(&data, &data)?
            }
        }
    };

    session.finish()?;
    Ok(output)
}

fn item_row(item: &SportItemData) -> [String; 4] {
    [
        item.name.clone(),
        format::non_empty_or_dash(Some(item.value.as_str())),
        format::non_empty_or_dash(item.score.as_deref()),
        format::non_empty_or_dash(item.rating.as_deref()),
    ]
}

fn report_title(report: &SportReportData) -> String {
    let mut title = format!("体测成绩 · {}", report.semester_name);
    if let Some(status) = report.status.as_deref().filter(|text| !text.is_empty()) {
        title.push_str(&format!(" · 体测状态 {status}"));
    }
    if let Some(total) = report.total.as_deref().filter(|text| !text.is_empty()) {
        title.push_str(&format!(" · 总分 {total}"));
    }
    title
}

impl From<&SportReportData> for Type {
    fn from(data: &SportReportData) -> Self {
        let mut table = Table::new(report_title(data), ["项目", "结果", "得分", "等级"]).index(1);
        for item in &data.items {
            table.push_row(item_row(item));
        }
        table.into()
    }
}

impl From<&SportSemestersData> for Type {
    fn from(data: &SportSemestersData) -> Self {
        let mut table = Table::new("体测学期", ["学期", "编号", "状态"]).index(1);
        for semester in &data.semesters {
            let current = data
                .current_semester_id
                .as_deref()
                .is_some_and(|current| current == semester.id);
            table.push_row([
                semester.name.clone(),
                semester.id.clone(),
                if current { "当前" } else { "-" }.to_owned(),
            ]);
        }
        table.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::output::{Render, Theme};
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
    fn report_json_is_semantic_and_human_contains_rows() {
        let data = SportReportData::from(&sample_report());
        let output = Output::new(&data, &data).expect("构造输出");

        assert_eq!(output.data()["semester_id"], "2001");
        assert_eq!(output.data()["semester_name"], "2001-2002学年第一学期");
        assert_eq!(output.data()["status"], "缺项");
        assert_eq!(output.data()["total"], "78.5");
        assert_eq!(output.data()["items"][0]["name"], "身高");
        assert_eq!(output.data()["items"][1]["score"], "100");
        assert_eq!(output.data()["items"][1]["rating"], "正常");

        let text = output.human().human(&Theme::NoColor, 120);
        assert!(
            text.contains("体测成绩 · 2001-2002学年第一学期 · 体测状态 缺项 · 总分 78.5"),
            "{text}"
        );
        assert!(text.contains("项目"), "{text}");
        assert!(text.contains("身高"), "{text}");
        assert!(text.contains("170.0 cm"), "{text}");
        assert!(text.contains("BMI"), "{text}");
        assert!(text.contains("正常"), "{text}");
    }

    #[test]
    fn semesters_json_marks_current_and_human_shows_status() {
        let data = SportSemestersData::from(&sample_report());
        let output = Output::new(&data, &data).expect("构造输出");

        assert_eq!(output.data()["current_semester_id"], "2001");
        assert_eq!(output.data()["semesters"][0]["id"], "2001");
        assert_eq!(
            output.data()["semesters"][1]["name"],
            "2000-2001学年第二学期"
        );

        let text = output.human().human(&Theme::NoColor, 120);
        assert!(text.contains("体测学期"), "{text}");
        assert!(text.contains("2001-2002学年第一学期"), "{text}");
        assert!(text.contains("当前"), "{text}");
        assert!(text.contains("2000-2001学年第二学期"), "{text}");
    }
}
