//! grade 命令处理

use std::path::Path;

use rust_decimal::Decimal;

use crate::app::open_store;
use crate::auth::{session, store};
use crate::cli::grade::{GradeArgs, GradeCommand};
use crate::common::time;
use crate::error::AppError;
use crate::output::{Table, Type};
use crate::providers::mhub;
use crate::providers::mhub::grade as grade_provider;
use crate::providers::mhub::grade::{
    AllGrades, CourseInfo, SemesterGrade, YearGrade, current_term,
};
use crate::state::http::HttpClient;

pub async fn run(args: GradeArgs, dump_dir: Option<&Path>) -> Result<Type, AppError> {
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
            GradeCommand::Semester(semester_args) => {
                let (year, term) = match (semester_args.year, semester_args.semester) {
                    (Some(year), Some(term)) => (year, term),
                    _ => current_term(time::today()),
                };
                let grade = grade_provider::query_semester_grade(&mut site, year, term).await?;
                semester_table(&grade)
            }
            GradeCommand::Year(year_args) => {
                let year = year_args
                    .year
                    .unwrap_or_else(|| current_term(time::today()).0);
                let grade = grade_provider::query_year_grade(&mut site, year).await?;
                year_table(&grade)
            }
            GradeCommand::All(all_args) => {
                let grades = if all_args.gpa {
                    grade_provider::query_all_grades_with_courses(&mut site).await?
                } else {
                    grade_provider::query_all_grades(&mut site).await?
                };
                all_table(&grades)
            }
        }
    };

    if jar != original_cookies {
        session::update_cookies(&credential_store, &jar).map_err(store::to_app_error)?;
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

fn semester_title(grade: &SemesterGrade) -> String {
    let mut title = format!(
        "成绩 · {} {} · 绩点 {}",
        grade.year,
        grade.term,
        format_decimal(grade.gpa, 2)
    );
    if let Some(weighted_avg) = grade.weighted_avg {
        title.push_str(&format!(" · 加权平均 {weighted_avg}"));
    }
    if let Some(required_credits) = grade.required_credits {
        title.push_str(&format!(" · 必修学分 {required_credits}"));
    }
    if let Some(total_credits) = grade.total_credits {
        title.push_str(&format!(" · 总学分 {total_credits}"));
    }
    title
}

fn semester_table(grade: &SemesterGrade) -> Type {
    let mut table = Table::new(
        semester_title(grade),
        ["课程", "学分", "成绩", "绩点", "备注"],
    )
    .index(1);
    for course in &grade.courses {
        table.push_row([
            course.name.clone(),
            format_optional_decimal(course.credits),
            format_score(course),
            course
                .gpa
                .map(|gpa| format_decimal(gpa, 1))
                .unwrap_or_else(|| "-".to_owned()),
            course.remark.clone().unwrap_or_else(|| "-".to_owned()),
        ]);
    }
    table.into()
}

fn year_table(grade: &YearGrade) -> Type {
    let mut title = format!(
        "学年成绩 · {} · 学年绩点 {}",
        grade.year,
        format_decimal(grade.gpa, 2)
    );
    if let Some(weighted_avg) = grade.year_weighted_avg {
        title.push_str(&format!(" · 学年加权平均 {weighted_avg}"));
    }
    let mut table = Table::new(title, ["学期", "课程", "学分", "成绩", "绩点", "备注"]).index(1);
    for semester in &grade.semesters {
        for course in &semester.courses {
            table.push_row([
                semester.term.to_string(),
                course.name.clone(),
                format_optional_decimal(course.credits),
                format_score(course),
                course
                    .gpa
                    .map(|gpa| format_decimal(gpa, 1))
                    .unwrap_or_else(|| "-".to_owned()),
                course.remark.clone().unwrap_or_else(|| "-".to_owned()),
            ]);
        }
    }
    table.into()
}

fn all_table(grades: &AllGrades) -> Type {
    let mut title = format!(
        "全部成绩 · 总绩点 {} · 加权平均 {}",
        format_decimal(grades.gpa, 2),
        format_optional_decimal(grades.total_weighted_avg)
    );
    title.push_str(&format!(
        " · 总学分 {}",
        format_optional_decimal(grades.total_credits)
    ));
    let mut table = Table::new(
        title,
        [
            "学年",
            "学年绩点",
            "学期",
            "加权平均",
            "学期绩点",
            "必修学分",
            "总学分",
        ],
    )
    .index(1);
    for year in &grades.years {
        for semester in &year.semesters {
            table.push_row([
                year.year.to_string(),
                format_decimal(year.gpa, 2),
                semester.term.to_string(),
                format_optional_decimal(semester.weighted_avg),
                format_decimal(semester.gpa, 2),
                format_optional_decimal(semester.required_credits),
                format_optional_decimal(semester.total_credits),
            ]);
        }
    }
    table.into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::output::{Render, Theme};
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
        let text = semester_table(&sample_semester()).human(&Theme::NoColor, 120);
        assert!(text.contains("2026 ～ 2027"), "{text}");
        assert!(text.contains("第一学期"), "{text}");
        assert!(text.contains("测试课程甲"), "{text}");
        assert!(text.contains("4.5"), "{text}");
        assert!(text.contains("缓考"), "{text}");
        assert!(text.contains("加权平均 85.00"), "{text}");
        assert!(text.contains("绩点 4.00"), "{text}");
    }

    #[test]
    fn formats_empty_semester_grade() {
        let mut semester = sample_semester();
        semester.courses.clear();
        let text = semester_table(&semester).human(&Theme::NoColor, 120);
        assert!(text.contains("暂无数据"), "{text}");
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
        let text = all_table(&all).human(&Theme::NoColor, 120);
        assert!(text.contains("全部成绩"), "{text}");
        assert!(text.contains("2026 ～ 2027"), "{text}");
        assert!(text.contains("学期绩点"), "{text}");
        assert!(text.contains("总绩点 4.00"), "{text}");
    }
}
