//! exam 命令处理

use crate::app::open_store;
use crate::auth::{session, store};
use crate::cli::exam::{ExamArgs, ExamCommand};
use crate::common::semester::SemesterCode;
use crate::config::{Config, CredentialStoreKind};
use crate::error::AppError;
use crate::providers::mhub::exam::{self, Exam, Semester};
use crate::state::http::HttpClient;

pub async fn run(
    store_kind: Option<CredentialStoreKind>,
    args: ExamArgs,
) -> Result<String, AppError> {
    let config = Config::resolve(store_kind)?;
    let credential_store = open_store(&config)?;

    let Some(saved) = session::load(credential_store.as_ref()).map_err(store::to_app_error)? else {
        return Err(AppError::auth_required("未登录").with_hint("运行 hust auth login"));
    };
    let original_cookies = saved.cookies.clone();
    let mut jar = saved.cookies;

    let client = HttpClient::new()?;
    let output = match args.command {
        Some(ExamCommand::List) => {
            let semesters = exam::fetch_semesters(&client, &mut jar).await?;
            format_semesters(&semesters)
        }
        None => {
            let semester = match args.semester {
                Some(code) => code,
                None => exam::fetch_current_semester(&client, &mut jar).await?.code,
            };
            let exams = exam::query_exams(
                &client,
                &mut jar,
                &semester,
                args.course.as_deref(),
                args.exam_type,
            )
            .await?;
            format_exams(&exams, &semester)
        }
    };

    if jar != original_cookies {
        session::update_cookies(credential_store.as_ref(), &jar).map_err(store::to_app_error)?;
    }

    Ok(output)
}

fn non_empty(value: &Option<String>) -> Option<&str> {
    value.as_deref().filter(|text| !text.is_empty())
}

fn format_exams(exams: &[Exam], semester: &SemesterCode) -> String {
    if exams.is_empty() {
        return format!("学期 {semester} 未查询到考试安排。");
    }

    let mut out = format!("学期 {semester} 共 {} 场考试：\n", exams.len());
    for (index, exam) in exams.iter().enumerate() {
        out.push_str(&format!("\n{}. {}\n", index + 1, exam.course_name));
        out.push_str(&format!("   考试时间：{}\n", exam.exam_date));
        if let Some(classroom) = non_empty(&exam.classroom) {
            out.push_str(&format!("   考试地点：{classroom}\n"));
        }
        out.push_str(&format!("   考试类型：{}\n", exam.exam_type));
        if let Some(department) = non_empty(&exam.department) {
            out.push_str(&format!("   开课院系：{department}\n"));
        }
        if let Some(semester_name) = non_empty(&exam.semester_name) {
            out.push_str(&format!("   学期：{semester_name}\n"));
        }
    }
    out
}

fn format_semesters(semesters: &[Semester]) -> String {
    if semesters.is_empty() {
        return "未查询到可用学期。".to_owned();
    }

    let mut out = String::from("可用学期：\n");
    for semesters in semesters {
        out.push_str(&format!(
            "  {}（{}）\n    时间：{} ~ {}\n",
            semesters.name, semesters.code, semesters.start_date, semesters.end_date
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::mhub::exam::{ExamDate, ExamPeriod, ExamType};
    use jiff::civil::Date;

    fn sample_exam() -> Exam {
        Exam {
            course_name: "高等数学".to_owned(),
            exam_date: ExamDate {
                date: Date::new(2026, 5, 30).expect("构造日期"),
                period: Some(ExamPeriod::Morning),
            },
            classroom: Some("示例楼101".to_owned()),
            exam_type: ExamType::Normal,
            department: Some("数学与统计学院".to_owned()),
            semester_name: Some("2025-2026学年第2学期".to_owned()),
            semester_code: "20252".parse().expect("构造学期代码"),
            student_id: Some("U000000001".to_owned()),
            student_name: Some("张三".to_owned()),
        }
    }

    #[test]
    fn formats_empty_exam_list() {
        let semester: SemesterCode = "20252".parse().expect("构造学期代码");
        assert_eq!(
            format_exams(&[], &semester),
            "学期 20252 未查询到考试安排。"
        );
    }

    #[test]
    fn formats_exam_details() {
        let semester: SemesterCode = "20252".parse().expect("构造学期代码");
        let text = format_exams(&[sample_exam()], &semester);
        assert!(text.contains("学期 20252 共 1 场考试："), "{text}");
        assert!(text.contains("1. 高等数学"), "{text}");
        assert!(text.contains("考试时间：2026-05-30 上午"), "{text}");
        assert!(text.contains("考试地点：示例楼101"), "{text}");
        assert!(text.contains("考试类型：正常考试"), "{text}");
        assert!(text.contains("开课院系：数学与统计学院"), "{text}");
    }
}
