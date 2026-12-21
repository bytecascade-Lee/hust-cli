//! grade 命令处理

use rust_decimal::Decimal;

use crate::app::open_store;
use crate::auth::{session, store};
use crate::cli::grade::{GradeArgs, GradeCommand};
use crate::common::time;
use crate::config::{Config, CredentialStoreKind};
use crate::error::AppError;
use crate::providers::mhub::grade as grade_provider;
use crate::providers::mhub::grade::{
    AllGrades, CourseInfo, SemesterGrade, YearGrade, current_term,
};
use crate::state::http::HttpClient;

pub async fn run(
    store_kind: Option<CredentialStoreKind>,
    args: GradeArgs,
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
        GradeCommand::Semester(semester_args) => {
            let (year, term) = match (semester_args.year, semester_args.semester) {
                (Some(year), Some(term)) => (year, term),
                _ => current_term(time::today()),
            };
            let grade = grade_provider::query_semester_grade(&client, &mut jar, year, term).await?;
            format_semester(&grade)
        }
        GradeCommand::Year(year_args) => {
            let year = year_args
                .year
                .unwrap_or_else(|| current_term(time::today()).0);
            let grade = grade_provider::query_year_grade(&client, &mut jar, year).await?;
            format_year(&grade)
        }
        GradeCommand::All(all_args) => {
            let grades = if all_args.gpa {
                grade_provider::query_all_grades_with_courses(&client, &mut jar).await?
            } else {
                grade_provider::query_all_grades(&client, &mut jar).await?
            };
            format_all(&grades)
        }
    };

    if jar != original_cookies {
        session::update_cookies(credential_store.as_ref(), &jar).map_err(store::to_app_error)?;
    }

    Ok(output)
}

fn format_decimal(value: Decimal, precision: usize) -> String {
    format!("{value:.precision$}")
}

fn format_optional_decimal(value: Option<Decimal>) -> String {
    match value {
        Some(value) => value.to_string(),
        None => "-".to_owned(),
    }
}

fn format_score(course: &CourseInfo) -> String {
    match &course.grade {
        Some(grade) => grade.to_string(),
        None => "-".to_owned(),
    }
}

fn format_courses(out: &mut String, courses: &[CourseInfo], indent: &str) {
    for (index, course) in courses.iter().enumerate() {
        out.push_str(&format!("{indent}{}. {}\n", index + 1, course.name));
        out.push_str(&format!(
            "{indent}   学分：{}    成绩：{}",
            format_optional_decimal(course.credits),
            format_score(course)
        ));
        if let Some(gpa) = course.gpa {
            out.push_str(&format!("    绩点：{}", format_decimal(gpa, 1)));
        }
        out.push('\n');
        if let Some(remark) = course.remark.as_deref() {
            out.push_str(&format!("{indent}   备注：{remark}\n"));
        }
    }
}

fn format_semester_summary(out: &mut String, semester: &SemesterGrade, indent: &str) {
    if let Some(weighted_avg) = semester.weighted_avg {
        out.push_str(&format!("{indent}加权平均成绩：{}\n", weighted_avg));
    }
    out.push_str(&format!(
        "{indent}学期绩点：{}\n",
        format_decimal(semester.gpa, 2)
    ));
    if let Some(required_credits) = semester.required_credits {
        out.push_str(&format!("{indent}必修课总学分：{required_credits}\n"));
    }
    if let Some(total_credits) = semester.total_credits {
        out.push_str(&format!("{indent}总学分：{total_credits}\n"));
    }
}

fn format_semester(grade: &SemesterGrade) -> String {
    let mut out = format!("学年：{}\n学期：{}\n", grade.year, grade.term);
    if grade.courses.is_empty() {
        out.push_str("\n暂无课程成绩。\n");
    } else {
        out.push_str(&format!("\n共 {} 门课程：\n\n", grade.courses.len()));
        format_courses(&mut out, &grade.courses, "");
    }
    out.push('\n');
    format_semester_summary(&mut out, grade, "");
    out
}

fn format_year(grade: &YearGrade) -> String {
    let mut out = format!("学年：{}\n", grade.year);
    if let Some(weighted_avg) = grade.year_weighted_avg {
        out.push_str(&format!("学年加权平均成绩：{}\n", weighted_avg));
    }
    out.push_str(&format!("学年绩点：{}\n", format_decimal(grade.gpa, 2)));

    for semester in &grade.semesters {
        out.push_str(&format!("\n{}\n", semester.term));
        if semester.courses.is_empty() {
            out.push_str("  暂无课程成绩。\n");
        } else {
            format_courses(&mut out, &semester.courses, "  ");
        }
        format_semester_summary(&mut out, semester, "  ");
    }
    out
}

fn format_all(grades: &AllGrades) -> String {
    let mut out = String::from("全部成绩：\n");
    for year in &grades.years {
        out.push_str(&format!("\n学年：{}\n", year.year));
        if let Some(weighted_avg) = year.year_weighted_avg {
            out.push_str(&format!("  学年加权平均成绩：{}\n", weighted_avg));
        }
        out.push_str(&format!("  学年绩点：{}\n", format_decimal(year.gpa, 2)));
        for semester in &year.semesters {
            out.push_str(&format!("  {}\n", semester.term));
            if let Some(weighted_avg) = semester.weighted_avg {
                out.push_str(&format!("    学期加权平均成绩：{}\n", weighted_avg));
            }
            out.push_str(&format!(
                "    学期绩点：{}\n",
                format_decimal(semester.gpa, 2)
            ));
            if let Some(required_credits) = semester.required_credits {
                out.push_str(&format!("    必修学分：{}\n", required_credits));
            }
        }
    }

    out.push_str("\n总计：\n");
    out.push_str(&format!(
        "  总加权平均成绩：{}\n",
        format_optional_decimal(grades.total_weighted_avg)
    ));
    out.push_str(&format!("  总绩点：{}\n", format_decimal(grades.gpa, 2)));
    out.push_str(&format!(
        "  必修课总学分：{}\n",
        format_optional_decimal(grades.total_required_credits)
    ));
    out.push_str(&format!(
        "  公选课总学分：{}\n",
        format_optional_decimal(grades.total_elective_credits)
    ));
    out.push_str(&format!(
        "  总学分：{}\n",
        format_optional_decimal(grades.total_credits)
    ));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::mhub::grade::{AcademicYear, Score, SemesterTerm};
    use std::str::FromStr;

    fn decimal(text: &str) -> Decimal {
        Decimal::from_str(text).expect("解析小数")
    }

    fn sample_semester() -> SemesterGrade {
        SemesterGrade {
            year: AcademicYear::from_start(2026),
            term: SemesterTerm::First,
            weighted_avg: Some(decimal("85.00")),
            gpa: decimal("4.00"),
            required_credits: Some(decimal("5.00")),
            total_credits: Some(decimal("5.00")),
            courses: vec![
                CourseInfo {
                    name: "测试课程甲".to_owned(),
                    credits: Some(decimal("2.5")),
                    grade: Score::parse("90"),
                    gpa: Some(decimal("4.5")),
                    remark: None,
                },
                CourseInfo {
                    name: "测试课程乙".to_owned(),
                    credits: Some(decimal("2.5")),
                    grade: Score::parse("80"),
                    gpa: Some(decimal("3.5")),
                    remark: Some("缓考".to_owned()),
                },
            ],
        }
    }

    #[test]
    fn formats_semester_grade() {
        let text = format_semester(&sample_semester());
        assert!(text.contains("学年：2026 ～ 2027"), "{text}");
        assert!(text.contains("学期：第一学期"), "{text}");
        assert!(text.contains("1. 测试课程甲"), "{text}");
        assert!(text.contains("绩点：4.5"), "{text}");
        assert!(text.contains("备注：缓考"), "{text}");
        assert!(text.contains("加权平均成绩：85.00"), "{text}");
        assert!(text.contains("学期绩点：4.00"), "{text}");
    }

    #[test]
    fn formats_empty_semester_grade() {
        let mut semester = sample_semester();
        semester.courses.clear();
        let text = format_semester(&semester);
        assert!(text.contains("暂无课程成绩。"), "{text}");
    }

    #[test]
    fn formats_all_grades() {
        let semester = sample_semester();
        let year = YearGrade {
            year: AcademicYear::from_start(2026),
            year_weighted_avg: Some(decimal("85.00")),
            gpa: decimal("4.00"),
            semesters: vec![semester],
        };
        let all = AllGrades {
            years: vec![year],
            total_weighted_avg: Some(decimal("85.00")),
            gpa: decimal("4.00"),
            total_required_credits: Some(decimal("5.00")),
            total_elective_credits: Some(decimal("0")),
            total_credits: Some(decimal("5.00")),
        };
        let text = format_all(&all);
        assert!(text.contains("全部成绩："), "{text}");
        assert!(text.contains("学年：2026 ～ 2027"), "{text}");
        assert!(text.contains("学期绩点：4.00"), "{text}");
        assert!(text.contains("总绩点：4.00"), "{text}");
    }
}
