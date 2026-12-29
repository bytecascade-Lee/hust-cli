//! exam 命令处理

use std::path::Path;

use serde::Serialize;

use crate::app::format;
use crate::app::session::Session;
use crate::cli::exam::{ExamArgs, ExamCommand};
use crate::common::semester::SemesterCode;
use crate::error::AppError;
use crate::output::{Hint, HintLevel, Output, Table, Type};
use crate::providers::mhub;
use crate::providers::mhub::exam::{self, Exam, ExamPeriod, ExamType, Semester};

/// 考试记录
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ExamData {
    pub course_name: String,
    pub date: String,
    pub period: Option<String>,
    pub classroom: Option<String>,
    pub exam_type: String,
    pub department: Option<String>,
}

impl From<&Exam> for ExamData {
    fn from(exam: &Exam) -> Self {
        Self {
            course_name: exam.course_name.clone(),
            date: exam.exam_date.date.to_string(),
            period: period_key(exam.exam_date.period).map(str::to_owned),
            classroom: exam.classroom.clone(),
            exam_type: exam_type_key(exam.exam_type).to_owned(),
            department: exam.department.clone(),
        }
    }
}

/// 考试安排
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ExamListData {
    pub semester: String,
    pub exams: Vec<ExamData>,
}

impl ExamListData {
    pub fn new(semester: &SemesterCode, exams: &[Exam]) -> Self {
        Self {
            semester: semester.to_string(),
            exams: exams.iter().map(ExamData::from).collect(),
        }
    }
}

/// 学期
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SemesterData {
    pub code: String,
    pub name: String,
    pub short_name: Option<String>,
    pub start_date: String,
    pub end_date: String,
}

impl From<&Semester> for SemesterData {
    fn from(semester: &Semester) -> Self {
        Self {
            code: semester.code.to_string(),
            name: semester.name.clone(),
            short_name: semester.short_name.clone(),
            start_date: semester.start_date.to_string(),
            end_date: semester.end_date.to_string(),
        }
    }
}

/// 可用学期
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SemestersData {
    pub semesters: Vec<SemesterData>,
}

impl From<&[Semester]> for SemestersData {
    fn from(semesters: &[Semester]) -> Self {
        Self {
            semesters: semesters.iter().map(SemesterData::from).collect(),
        }
    }
}

pub async fn run(args: ExamArgs, dump_dir: Option<&Path>) -> Result<Output, AppError> {
    let mut session = Session::open(dump_dir)?;

    let output = {
        let mut site = mhub::site(&session.http, &mut session.cookies);
        match args.command {
            Some(ExamCommand::Semesters) => {
                let semesters = exam::fetch_semesters(&mut site).await?;
                let data = SemestersData::from(semesters.as_slice());
                Output::new(&data, &data)?
            }
            None => {
                let semester = match args.semester {
                    Some(code) => code,
                    None => exam::fetch_current_semester(&mut site).await?.code,
                };
                let exams =
                    exam::query_exams(&mut site, &semester, args.course.as_deref(), args.exam_type)
                        .await?;
                let data = ExamListData::new(&semester, &exams);
                Output::new(&data, &data)?
            }
        }
    };

    session.finish()?;
    Ok(output)
}

fn period_key(period: Option<ExamPeriod>) -> Option<&'static str> {
    period.map(|period| match period {
        ExamPeriod::Morning => "morning",
        ExamPeriod::Afternoon => "afternoon",
        ExamPeriod::Evening => "evening",
    })
}

fn period_label(period: Option<&str>) -> Option<&'static str> {
    match period {
        Some("morning") => Some("上午"),
        Some("afternoon") => Some("下午"),
        Some("evening") => Some("晚上"),
        _ => None,
    }
}

fn exam_type_key(exam_type: ExamType) -> &'static str {
    match exam_type {
        ExamType::Normal => "normal",
        ExamType::Makeup => "makeup",
    }
}

fn exam_type_label(exam_type: &str) -> &'static str {
    match exam_type {
        "makeup" => "补考",
        _ => "正常考试",
    }
}

fn exam_time_text(exam: &ExamData) -> String {
    match period_label(exam.period.as_deref()) {
        Some(period) => format!("{} {period}", exam.date),
        None => exam.date.clone(),
    }
}

impl From<&ExamListData> for Type {
    fn from(data: &ExamListData) -> Self {
        if data.exams.is_empty() {
            return Hint::new(
                HintLevel::Info,
                format!("学期 {} 未查询到考试安排。", data.semester),
            )
            .into();
        }

        let mut table = Table::new(
            format!(
                "考试安排 · 学期 {} · 共 {} 场",
                data.semester,
                data.exams.len()
            ),
            ["课程", "时间", "地点", "类型", "院系"],
        )
        .index(1);
        for exam in &data.exams {
            table.push_row([
                exam.course_name.clone(),
                exam_time_text(exam),
                format::non_empty_or_dash(exam.classroom.as_deref()),
                exam_type_label(&exam.exam_type).to_owned(),
                format::non_empty_or_dash(exam.department.as_deref()),
            ]);
        }
        table.into()
    }
}

impl From<&SemestersData> for Type {
    fn from(data: &SemestersData) -> Self {
        if data.semesters.is_empty() {
            return Hint::new(HintLevel::Info, "未查询到可用学期。").into();
        }

        let mut table = Table::new("可用学期", ["代码", "学期", "开始日期", "结束日期"]).index(1);
        for semester in &data.semesters {
            table.push_row([
                semester.code.clone(),
                semester.name.clone(),
                semester.start_date.clone(),
                semester.end_date.clone(),
            ]);
        }
        table.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::output::{Render, Theme};
    use crate::providers::mhub::exam::{ExamDate, ExamPeriod, ExamType};
    use jiff::civil::Date;

    fn sample_exam() -> Exam {
        Exam {
            course_name: "高等数学".to_owned(),
            exam_date: ExamDate {
                date: Date::new(2001, 5, 30).expect("构造日期"),
                period: Some(ExamPeriod::Morning),
            },
            classroom: Some("示例楼101".to_owned()),
            exam_type: ExamType::Normal,
            department: Some("数学与统计学院".to_owned()),
            semester_name: Some("2000-2001学年第2学期".to_owned()),
            semester_code: "20002".parse().expect("构造学期代码"),
            student_id: Some("U000000001".to_owned()),
            student_name: Some("张三".to_owned()),
        }
    }

    #[test]
    fn empty_exam_list_keeps_array_and_shows_hint() {
        let semester: SemesterCode = "20002".parse().expect("构造学期代码");
        let data = ExamListData::new(&semester, &[]);
        let output = Output::new(&data, &data).expect("构造输出");
        assert_eq!(output.data()["semester"], "20002");
        assert_eq!(output.data()["exams"], serde_json::json!([]));

        let text = output.human().human(&Theme::NoColor, 80);
        assert!(text.contains("未查询到考试安排"), "{text}");
    }

    #[test]
    fn exam_json_is_semantic_and_human_formats_details() {
        let semester: SemesterCode = "20002".parse().expect("构造学期代码");
        let data = ExamListData::new(&semester, &[sample_exam()]);
        let output = Output::new(&data, &data).expect("构造输出");

        assert_eq!(output.data()["semester"], "20002");
        assert_eq!(output.data()["exams"][0]["course_name"], "高等数学");
        assert_eq!(output.data()["exams"][0]["date"], "2001-05-30");
        assert_eq!(output.data()["exams"][0]["period"], "morning");
        assert_eq!(output.data()["exams"][0]["exam_type"], "normal");
        assert!(output.data().get("headers").is_none());

        let text = output.human().human(&Theme::NoColor, 100);
        assert!(text.contains("考试安排 · 学期 20002 · 共 1 场"), "{text}");
        assert!(text.contains("高等数学"), "{text}");
        assert!(text.contains("2001-05-30 上午"), "{text}");
        assert!(text.contains("示例楼101"), "{text}");
        assert!(text.contains("正常考试"), "{text}");
        assert!(text.contains("数学与统计学院"), "{text}");
    }
}
