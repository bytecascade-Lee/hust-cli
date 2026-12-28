//! exam 命令处理

use std::path::Path;

use crate::app::open_store;
use crate::auth::{session, store};
use crate::cli::exam::{ExamArgs, ExamCommand};
use crate::common::semester::SemesterCode;
use crate::error::AppError;
use crate::output::{Hint, HintLevel, Table, Type};
use crate::providers::mhub;
use crate::providers::mhub::exam::{self, Exam, Semester};
use crate::state::http::HttpClient;

pub async fn run(args: ExamArgs, dump_dir: Option<&Path>) -> Result<Type, AppError> {
    let credential_store = open_store();

    let Some(saved) = session::load(&credential_store).map_err(store::to_app_error)? else {
        return Err(AppError::auth_required("未登录").with_hint("运行 hust auth login"));
    };
    let original_cookies = saved.cookies.clone();
    let mut jar = saved.cookies;

    let client = HttpClient::with_dump_dir(dump_dir)?;
    let output = {
        let mut site = mhub::site(&client, &mut jar);
        match args.command {
            Some(ExamCommand::List) => {
                let semesters = exam::fetch_semesters(&mut site).await?;
                semesters_table(&semesters)
            }
            None => {
                let semester = match args.semester {
                    Some(code) => code,
                    None => exam::fetch_current_semester(&mut site).await?.code,
                };
                let exams =
                    exam::query_exams(&mut site, &semester, args.course.as_deref(), args.exam_type)
                        .await?;
                exams_table(&exams, &semester)
            }
        }
    };

    if jar != original_cookies {
        session::update_cookies(&credential_store, &jar).map_err(store::to_app_error)?;
    }

    Ok(output)
}

fn non_empty(value: &Option<String>) -> Option<&str> {
    value.as_deref().filter(|text| !text.is_empty())
}

fn exams_table(exams: &[Exam], semester: &SemesterCode) -> Type {
    if exams.is_empty() {
        return Hint::new(
            HintLevel::Info,
            format!("学期 {semester} 未查询到考试安排。"),
        )
        .into();
    }

    let mut table = Table::new(
        format!("考试安排 · 学期 {semester} · 共 {} 场", exams.len()),
        ["课程", "时间", "地点", "类型", "院系"],
    )
    .index(1);
    for exam in exams {
        table.push_row([
            exam.course_name.clone(),
            exam.exam_date.to_string(),
            non_empty(&exam.classroom).unwrap_or("-").to_owned(),
            exam.exam_type.to_string(),
            non_empty(&exam.department).unwrap_or("-").to_owned(),
        ]);
    }
    table.into()
}

fn semesters_table(semesters: &[Semester]) -> Type {
    if semesters.is_empty() {
        return Hint::new(HintLevel::Info, "未查询到可用学期。").into();
    }

    let mut table = Table::new("可用学期", ["代码", "学期", "开始日期", "结束日期"]).index(1);
    for semester in semesters {
        table.push_row([
            semester.code.to_string(),
            semester.name.clone(),
            semester.start_date.to_string(),
            semester.end_date.to_string(),
        ]);
    }
    table.into()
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
    fn formats_empty_exam_list_as_hint() {
        let semester: SemesterCode = "20002".parse().expect("构造学期代码");
        let output = exams_table(&[], &semester);
        let text = output.human(&Theme::NoColor, 80);
        assert!(text.contains("未查询到考试安排"), "{text}");
    }

    #[test]
    fn formats_exam_table_details() {
        let semester: SemesterCode = "20002".parse().expect("构造学期代码");
        let output = exams_table(&[sample_exam()], &semester);
        let text = output.human(&Theme::NoColor, 100);
        assert!(text.contains("考试安排 · 学期 20002 · 共 1 场"), "{text}");
        assert!(text.contains("高等数学"), "{text}");
        assert!(text.contains("2001-05-30 上午"), "{text}");
        assert!(text.contains("示例楼101"), "{text}");
        assert!(text.contains("正常考试"), "{text}");
        assert!(text.contains("数学与统计学院"), "{text}");
    }
}
