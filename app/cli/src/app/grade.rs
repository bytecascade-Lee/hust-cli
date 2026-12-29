//! grade 命令处理

use std::path::Path;

use serde::Serialize;

use crate::app::session::Session;
use crate::cli::grade::{GradeArgs, GradeCommand};
use crate::common::time;
use crate::error::AppError;
use crate::output::{Output, Table, Type};
use crate::providers::mhub;
use crate::providers::mhub::grade as grade_provider;
use crate::providers::mhub::grade::{
    AcademicYear, AllGrades, CourseInfo, SemesterGrade, SemesterTerm, YearGrade, current_term,
};

/// 学年
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AcademicYearData {
    pub start: u16,
    pub end: u16,
}

impl From<&AcademicYear> for AcademicYearData {
    fn from(year: &AcademicYear) -> Self {
        Self {
            start: year.start,
            end: year.end,
        }
    }
}

impl AcademicYearData {
    pub fn label(&self) -> String {
        format!("{} ～ {}", self.start, self.end)
    }
}

/// 单门课程成绩
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CourseGradeData {
    pub name: String,
    pub credits: Option<String>,
    pub score: Option<String>,
    pub gpa: Option<String>,
    pub remark: Option<String>,
}

impl From<&CourseInfo> for CourseGradeData {
    fn from(course: &CourseInfo) -> Self {
        Self {
            name: course.name.clone(),
            credits: course.credits.map(|value| value.to_string()),
            score: course.grade.as_ref().map(ToString::to_string),
            gpa: course.gpa.map(|value| format!("{value:.1}")),
            remark: course.remark.clone(),
        }
    }
}

/// 单学期成绩
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SemesterGradeData {
    pub academic_year: AcademicYearData,
    pub term: String,
    pub weighted_avg: Option<String>,
    pub gpa: String,
    pub required_credits: Option<String>,
    pub total_credits: Option<String>,
    pub courses: Vec<CourseGradeData>,
}

impl From<&SemesterGrade> for SemesterGradeData {
    fn from(grade: &SemesterGrade) -> Self {
        Self {
            academic_year: AcademicYearData::from(&grade.year),
            term: term_key(grade.term).to_owned(),
            weighted_avg: grade.weighted_avg.map(|value| value.to_string()),
            gpa: format!("{:.2}", grade.gpa),
            required_credits: grade.required_credits.map(|value| value.to_string()),
            total_credits: grade.total_credits.map(|value| value.to_string()),
            courses: grade.courses.iter().map(CourseGradeData::from).collect(),
        }
    }
}

/// 单学年成绩
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct YearGradeData {
    pub academic_year: AcademicYearData,
    pub year_weighted_avg: Option<String>,
    pub gpa: String,
    pub semesters: Vec<SemesterGradeData>,
}

impl From<&YearGrade> for YearGradeData {
    fn from(grade: &YearGrade) -> Self {
        Self {
            academic_year: AcademicYearData::from(&grade.year),
            year_weighted_avg: grade.year_weighted_avg.map(|value| value.to_string()),
            gpa: format!("{:.2}", grade.gpa),
            semesters: grade
                .semesters
                .iter()
                .map(SemesterGradeData::from)
                .collect(),
        }
    }
}

/// 全部成绩
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct AllGradesData {
    pub years: Vec<YearGradeData>,
    pub total_weighted_avg: Option<String>,
    pub gpa: String,
    pub total_required_credits: Option<String>,
    pub total_elective_credits: Option<String>,
    pub total_credits: Option<String>,
}

impl From<&AllGrades> for AllGradesData {
    fn from(grades: &AllGrades) -> Self {
        Self {
            years: grades.years.iter().map(YearGradeData::from).collect(),
            total_weighted_avg: grades.total_weighted_avg.map(|value| value.to_string()),
            gpa: format!("{:.2}", grades.gpa),
            total_required_credits: grades.total_required_credits.map(|value| value.to_string()),
            total_elective_credits: grades.total_elective_credits.map(|value| value.to_string()),
            total_credits: grades.total_credits.map(|value| value.to_string()),
        }
    }
}

pub async fn run(args: GradeArgs, dump_dir: Option<&Path>) -> Result<Output, AppError> {
    let mut session = Session::open(dump_dir)?;

    let output = {
        let mut site = mhub::site(&session.http, &mut session.cookies);
        match args.command {
            GradeCommand::Semester(semester_args) => {
                let (year, term) = match (semester_args.year, semester_args.semester) {
                    (Some(year), Some(term)) => (year, term),
                    _ => current_term(time::today()),
                };
                let grade = grade_provider::query_semester_grade(&mut site, year, term).await?;
                let data = SemesterGradeData::from(&grade);
                Output::new(&data, &data)?
            }
            GradeCommand::Year(year_args) => {
                let year = year_args
                    .year
                    .unwrap_or_else(|| current_term(time::today()).0);
                let grade = grade_provider::query_year_grade(&mut site, year).await?;
                let data = YearGradeData::from(&grade);
                Output::new(&data, &data)?
            }
            GradeCommand::All(all_args) => {
                let grades = if all_args.gpa {
                    grade_provider::query_all_grades_with_courses(&mut site).await?
                } else {
                    grade_provider::query_all_grades(&mut site).await?
                };
                let data = AllGradesData::from(&grades);
                Output::new(&data, &data)?
            }
        }
    };

    session.finish()?;
    Ok(output)
}

fn term_key(term: SemesterTerm) -> &'static str {
    match term {
        SemesterTerm::First => "first",
        SemesterTerm::Second => "second",
    }
}

fn term_label(term: &str) -> &'static str {
    match term {
        "second" => "第二学期",
        _ => "第一学期",
    }
}

fn optional_text(value: Option<&str>) -> String {
    value.unwrap_or("-").to_owned()
}

fn course_score(course: &CourseGradeData) -> String {
    optional_text(course.score.as_deref())
}

impl SemesterGradeData {
    fn title(&self) -> String {
        let mut title = format!(
            "成绩 · {} {} · 绩点 {}",
            self.academic_year.label(),
            term_label(&self.term),
            self.gpa
        );
        if let Some(weighted_avg) = &self.weighted_avg {
            title.push_str(&format!(" · 加权平均 {weighted_avg}"));
        }
        if let Some(required_credits) = &self.required_credits {
            title.push_str(&format!(" · 必修学分 {required_credits}"));
        }
        if let Some(total_credits) = &self.total_credits {
            title.push_str(&format!(" · 总学分 {total_credits}"));
        }
        title
    }
}

impl From<&SemesterGradeData> for Type {
    fn from(grade: &SemesterGradeData) -> Self {
        let mut table =
            Table::new(grade.title(), ["课程", "学分", "成绩", "绩点", "备注"]).index(1);
        for course in &grade.courses {
            table.push_row([
                course.name.clone(),
                optional_text(course.credits.as_deref()),
                course_score(course),
                optional_text(course.gpa.as_deref()),
                optional_text(course.remark.as_deref()),
            ]);
        }
        table.into()
    }
}

impl From<&YearGradeData> for Type {
    fn from(grade: &YearGradeData) -> Self {
        let mut title = format!(
            "学年成绩 · {} · 学年绩点 {}",
            grade.academic_year.label(),
            grade.gpa
        );
        if let Some(weighted_avg) = &grade.year_weighted_avg {
            title.push_str(&format!(" · 学年加权平均 {weighted_avg}"));
        }
        let mut table =
            Table::new(title, ["学期", "课程", "学分", "成绩", "绩点", "备注"]).index(1);
        for semester in &grade.semesters {
            for course in &semester.courses {
                table.push_row([
                    term_label(&semester.term).to_owned(),
                    course.name.clone(),
                    optional_text(course.credits.as_deref()),
                    course_score(course),
                    optional_text(course.gpa.as_deref()),
                    optional_text(course.remark.as_deref()),
                ]);
            }
        }
        table.into()
    }
}

impl From<&AllGradesData> for Type {
    fn from(grades: &AllGradesData) -> Self {
        let mut title = format!(
            "全部成绩 · 总绩点 {} · 加权平均 {}",
            grades.gpa,
            optional_text(grades.total_weighted_avg.as_deref())
        );
        title.push_str(&format!(
            " · 总学分 {}",
            optional_text(grades.total_credits.as_deref())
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
                    year.academic_year.label(),
                    year.gpa.clone(),
                    term_label(&semester.term).to_owned(),
                    optional_text(semester.weighted_avg.as_deref()),
                    semester.gpa.clone(),
                    optional_text(semester.required_credits.as_deref()),
                    optional_text(semester.total_credits.as_deref()),
                ]);
            }
        }
        table.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::output::{Render, Theme};
    use crate::providers::mhub::grade::{AcademicYear, Score, SemesterTerm};
    use rust_decimal::Decimal;
    use std::str::FromStr;

    fn decimal(text: &str) -> Decimal {
        Decimal::from_str(text).expect("解析小数")
    }

    fn sample_semester() -> SemesterGrade {
        SemesterGrade {
            year: AcademicYear::from_start(2001),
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
    fn semester_json_is_semantic_and_human_contains_table() {
        let data = SemesterGradeData::from(&sample_semester());
        let output = Output::new(&data, &data).expect("构造输出");

        assert_eq!(output.data()["academic_year"]["start"], 2001);
        assert_eq!(output.data()["academic_year"]["end"], 2002);
        assert_eq!(output.data()["term"], "first");
        assert_eq!(output.data()["gpa"], "4.00");
        assert_eq!(output.data()["weighted_avg"], "85.00");
        assert_eq!(output.data()["courses"][0]["name"], "测试课程甲");
        assert_eq!(output.data()["courses"][0]["score"], "90");
        assert_eq!(output.data()["courses"][0]["gpa"], "4.5");

        let text = output.human().human(&Theme::NoColor, 120);
        assert!(text.contains("2001 ～ 2002"), "{text}");
        assert!(text.contains("第一学期"), "{text}");
        assert!(text.contains("测试课程甲"), "{text}");
        assert!(text.contains("4.5"), "{text}");
        assert!(text.contains("缓考"), "{text}");
        assert!(text.contains("加权平均 85.00"), "{text}");
        assert!(text.contains("绩点 4.00"), "{text}");
    }

    #[test]
    fn empty_semester_courses_keep_array_and_show_empty_table() {
        let mut semester = sample_semester();
        semester.courses.clear();
        let data = SemesterGradeData::from(&semester);
        let output = Output::new(&data, &data).expect("构造输出");
        assert_eq!(output.data()["courses"], serde_json::json!([]));
        let text = output.human().human(&Theme::NoColor, 120);
        assert!(text.contains("暂无数据"), "{text}");
    }

    #[test]
    fn all_grades_json_is_semantic_and_human_contains_summary() {
        let semester = sample_semester();
        let year = YearGrade {
            year: AcademicYear::from_start(2001),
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
        let data = AllGradesData::from(&all);
        let output = Output::new(&data, &data).expect("构造输出");

        assert_eq!(output.data()["gpa"], "4.00");
        assert_eq!(output.data()["total_credits"], "5.00");
        assert_eq!(output.data()["years"][0]["academic_year"]["start"], 2001);
        assert_eq!(output.data()["years"][0]["semesters"][0]["term"], "first");

        let text = output.human().human(&Theme::NoColor, 120);
        assert!(text.contains("全部成绩"), "{text}");
        assert!(text.contains("2001 ～ 2002"), "{text}");
        assert!(text.contains("学期绩点"), "{text}");
        assert!(text.contains("总绩点 4.00"), "{text}");
    }
}
