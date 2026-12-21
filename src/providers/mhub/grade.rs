//! mhub 成绩查询（HTML 页面解析与绩点计算）

use std::fmt;
use std::str::FromStr;

use clap::ValueEnum;
use jiff::civil::Date;
use reqwest::Method;
use rust_decimal::Decimal;
use scraper::{ElementRef, Html, Selector};

use crate::auth::mhub::{CAS_SERVICE_LOGIN_URL, MHUB_BASE_URL};
use crate::error::AppError;
use crate::providers::mhub::request_text;
use crate::state::cookies::CookieJar;
use crate::state::http::HttpClient;

const SEMESTER_GRADE_PATH: &str = "/CjcxController/fianCjInfo";
const ALL_GRADES_PATH: &str = "/CjcxController/lncjcx";

/// 学年（如 `2026 ～ 2027`）
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcademicYear {
    pub start: u16,
    pub end: u16,
}

impl AcademicYear {
    pub fn from_start(start: u16) -> Self {
        Self {
            start,
            end: start.saturating_add(1),
        }
    }

    fn parse(text: &str) -> Option<Self> {
        let mut numbers = text
            .split(|c: char| !c.is_ascii_digit())
            .filter(|part| !part.is_empty())
            .filter_map(|part| part.parse::<u16>().ok());
        let start = numbers.next()?;
        let end = numbers.next().unwrap_or_else(|| start.saturating_add(1));
        Some(Self { start, end })
    }
}

impl fmt::Display for AcademicYear {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} ～ {}", self.start, self.end)
    }
}

/// 学期
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum SemesterTerm {
    #[value(name = "1")]
    First,
    #[value(name = "2")]
    Second,
}

impl SemesterTerm {
    pub fn code(self) -> &'static str {
        match self {
            SemesterTerm::First => "1",
            SemesterTerm::Second => "2",
        }
    }

    fn from_chinese(text: &str) -> Option<Self> {
        match text.trim() {
            "第一学期" | "1" => Some(SemesterTerm::First),
            "第二学期" | "2" => Some(SemesterTerm::Second),
            _ => None,
        }
    }
}

impl fmt::Display for SemesterTerm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SemesterTerm::First => f.write_str("第一学期"),
            SemesterTerm::Second => f.write_str("第二学期"),
        }
    }
}

/// 根据日期推算当前学年与学期
pub fn current_term(date: Date) -> (u16, SemesterTerm) {
    let year = date.year();
    let month = date.month();
    if month >= 9 {
        (year as u16, SemesterTerm::First)
    } else if month >= 2 {
        ((year - 1) as u16, SemesterTerm::Second)
    } else {
        ((year - 1) as u16, SemesterTerm::First)
    }
}

/// 成绩值：数字成绩或等级成绩
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Score {
    Numeric(Decimal),
    Text(String),
}

impl Score {
    pub fn parse(text: &str) -> Option<Self> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return None;
        }
        match parse_decimal(trimmed) {
            Some(value) => Some(Score::Numeric(value)),
            None => Some(Score::Text(trimmed.to_owned())),
        }
    }

    pub fn numeric(&self) -> Option<Decimal> {
        match self {
            Score::Numeric(value) => Some(*value),
            Score::Text(_) => None,
        }
    }
}

impl fmt::Display for Score {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Score::Numeric(value) => value.fmt(f),
            Score::Text(text) => f.write_str(text),
        }
    }
}

/// 单门课程成绩
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CourseInfo {
    pub name: String,
    pub credits: Option<Decimal>,
    pub grade: Option<Score>,
    pub gpa: Option<Decimal>,
    pub remark: Option<String>,
}

impl CourseInfo {
    fn calculate_course_gpa(&mut self) {
        self.gpa = self
            .grade
            .as_ref()
            .and_then(Score::numeric)
            .map(calculate_gpa);
    }
}

/// 单学期成绩
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemesterGrade {
    pub year: AcademicYear,
    pub term: SemesterTerm,
    pub weighted_avg: Option<Decimal>,
    pub gpa: Decimal,
    pub required_credits: Option<Decimal>,
    pub total_credits: Option<Decimal>,
    pub courses: Vec<CourseInfo>,
}

/// 单学年成绩
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct YearGrade {
    pub year: AcademicYear,
    pub year_weighted_avg: Option<Decimal>,
    pub gpa: Decimal,
    pub semesters: Vec<SemesterGrade>,
}

/// 全部成绩汇总
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AllGrades {
    pub years: Vec<YearGrade>,
    pub total_weighted_avg: Option<Decimal>,
    pub gpa: Decimal,
    pub total_required_credits: Option<Decimal>,
    pub total_elective_credits: Option<Decimal>,
    pub total_credits: Option<Decimal>,
}

impl AllGrades {
    fn empty() -> Self {
        Self {
            years: Vec::new(),
            total_weighted_avg: None,
            gpa: Decimal::ZERO,
            total_required_credits: None,
            total_elective_credits: None,
            total_credits: None,
        }
    }
}

/// 按学校规则计算绩点：95+ 为 5.0，60–94 为 1.5 + (分数-60)*0.1，低于 60 为 0
pub fn calculate_gpa(score: Decimal) -> Decimal {
    let ninety_five = Decimal::from(95);
    if score >= ninety_five {
        return Decimal::new(50, 1);
    }
    let sixty = Decimal::from(60);
    if score < sixty {
        return Decimal::ZERO;
    }
    Decimal::new(15, 1) + (score - sixty) * Decimal::new(1, 1)
}

fn parse_decimal(text: &str) -> Option<Decimal> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return None;
    }
    Decimal::from_str(trimmed).ok()
}

fn course_gpa(course: &CourseInfo) -> Option<Decimal> {
    course.gpa.or_else(|| {
        course
            .grade
            .as_ref()
            .and_then(Score::numeric)
            .map(calculate_gpa)
    })
}

fn weighted_gpa<'a>(courses: impl Iterator<Item = &'a CourseInfo>) -> Decimal {
    let mut weighted = Decimal::ZERO;
    let mut credits = Decimal::ZERO;
    for course in courses {
        let Some(course_credits) = course.credits.filter(|value| *value > Decimal::ZERO) else {
            continue;
        };
        let Some(gpa) = course_gpa(course) else {
            continue;
        };
        weighted += gpa * course_credits;
        credits += course_credits;
    }
    if credits.is_zero() {
        Decimal::ZERO
    } else {
        (weighted / credits).round_dp(2)
    }
}

fn semester_average_weight(semester: &SemesterGrade) -> Decimal {
    semester
        .total_credits
        .filter(|value| *value > Decimal::ZERO)
        .or_else(|| {
            semester
                .required_credits
                .filter(|value| *value > Decimal::ZERO)
        })
        .unwrap_or(Decimal::ZERO)
}

fn weighted_semester_average<'a>(
    semesters: impl Iterator<Item = &'a SemesterGrade>,
) -> Option<Decimal> {
    let mut weighted = Decimal::ZERO;
    let mut credits = Decimal::ZERO;
    for semester in semesters {
        let Some(weighted_avg) = semester.weighted_avg else {
            continue;
        };
        let weight = semester_average_weight(semester);
        if weight <= Decimal::ZERO {
            continue;
        }
        weighted += weighted_avg * weight;
        credits += weight;
    }
    if credits.is_zero() {
        None
    } else {
        Some((weighted / credits).round_dp(2))
    }
}

fn weighted_score<'a>(courses: impl Iterator<Item = &'a CourseInfo>) -> Option<Decimal> {
    let mut weighted = Decimal::ZERO;
    let mut credits = Decimal::ZERO;
    for course in courses {
        let Some(course_credits) = course.credits.filter(|value| *value > Decimal::ZERO) else {
            continue;
        };
        let Some(score) = course.grade.as_ref().and_then(Score::numeric) else {
            continue;
        };
        weighted += score * course_credits;
        credits += course_credits;
    }
    if credits.is_zero() {
        None
    } else {
        Some((weighted / credits).round_dp(2))
    }
}

fn semester_weight(semester: &SemesterGrade) -> Decimal {
    let course_credits: Decimal = semester
        .courses
        .iter()
        .filter_map(|course| course.credits.filter(|value| *value > Decimal::ZERO))
        .sum();
    if course_credits > Decimal::ZERO {
        course_credits
    } else {
        semester.required_credits.unwrap_or(Decimal::ZERO)
    }
}

fn aggregate_semester_gpa<'a>(semesters: impl Iterator<Item = &'a SemesterGrade>) -> Decimal {
    let mut weighted = Decimal::ZERO;
    let mut credits = Decimal::ZERO;
    for semester in semesters {
        let weight = semester_weight(semester);
        if weight <= Decimal::ZERO {
            continue;
        }
        weighted += semester.gpa * weight;
        credits += weight;
    }
    if credits.is_zero() {
        Decimal::ZERO
    } else {
        (weighted / credits).round_dp(2)
    }
}

fn recalculate_all_gpas(all: &mut AllGrades) {
    for year in &mut all.years {
        for semester in &mut year.semesters {
            if !semester.courses.is_empty() {
                semester.gpa = weighted_gpa(semester.courses.iter());
            } else if let Some(weighted_avg) = semester.weighted_avg {
                semester.gpa = calculate_gpa(weighted_avg);
            }
        }
        year.gpa = aggregate_semester_gpa(year.semesters.iter());
    }
    all.gpa = aggregate_semester_gpa(all.years.iter().flat_map(|year| year.semesters.iter()));
}

fn normalized_text(element: ElementRef<'_>) -> String {
    element
        .text()
        .collect::<Vec<_>>()
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn parse_rows(html: &str) -> Result<Vec<Vec<String>>, AppError> {
    let document = Html::parse_document(html);
    let row_selector = Selector::parse("table tr")
        .map_err(|e| AppError::upstream(format!("成绩页面 HTML 解析失败：{e}")))?;
    let cell_selector = Selector::parse("td, th")
        .map_err(|e| AppError::upstream(format!("成绩页面 HTML 解析失败：{e}")))?;
    Ok(document
        .select(&row_selector)
        .map(|row| {
            row.select(&cell_selector)
                .map(normalized_text)
                .collect::<Vec<_>>()
        })
        .collect())
}

fn parse_semester_grade_html(
    html: &str,
    year: AcademicYear,
    term: SemesterTerm,
) -> Result<SemesterGrade, AppError> {
    let rows = parse_rows(html)?;
    let mut grade = SemesterGrade {
        year,
        term,
        weighted_avg: None,
        gpa: Decimal::ZERO,
        required_credits: None,
        total_credits: None,
        courses: Vec::new(),
    };

    for cells in rows {
        let Some(first) = cells.first().map(String::as_str) else {
            continue;
        };
        match first {
            "课程名称" => continue,
            "加权排名成绩" => {
                grade.weighted_avg = cells.get(1).and_then(|value| parse_decimal(value));
            }
            "必修课总学分" => {
                grade.required_credits = cells.get(1).and_then(|value| parse_decimal(value));
            }
            "总学分" => {
                grade.total_credits = cells.get(1).and_then(|value| parse_decimal(value));
            }
            "公选课总学分" => continue,
            _ => {
                if first.is_empty() || cells.len() < 3 {
                    continue;
                }
                let remark = cells
                    .get(3)
                    .map(|value| value.trim())
                    .filter(|value| !value.is_empty())
                    .map(str::to_owned);
                let mut course = CourseInfo {
                    name: first.to_owned(),
                    credits: cells.get(1).and_then(|value| parse_decimal(value)),
                    grade: cells.get(2).and_then(|value| Score::parse(value)),
                    gpa: None,
                    remark,
                };
                course.calculate_course_gpa();
                grade.courses.push(course);
            }
        }
    }

    grade.gpa = if grade.courses.is_empty() {
        grade
            .weighted_avg
            .map(calculate_gpa)
            .unwrap_or(Decimal::ZERO)
    } else {
        weighted_gpa(grade.courses.iter())
    };
    Ok(grade)
}

fn parse_all_grades_html(html: &str) -> Result<AllGrades, AppError> {
    let rows = parse_rows(html)?;
    let mut all = AllGrades::empty();
    let mut current_year: Option<AcademicYear> = None;

    for cells in rows {
        let Some(first) = cells.first().map(String::as_str) else {
            continue;
        };
        if first == "学年" {
            continue;
        }

        if cells.len() == 5
            && let Some(year) = AcademicYear::parse(first)
        {
            let term = SemesterTerm::from_chinese(&cells[1]).ok_or_else(|| {
                AppError::upstream(format!("历年成绩表格出现未知学期：{}", cells[1]))
            })?;
            let semester = SemesterGrade {
                year: year.clone(),
                term,
                weighted_avg: parse_decimal(&cells[2]),
                gpa: Decimal::ZERO,
                required_credits: parse_decimal(&cells[3]),
                total_credits: None,
                courses: Vec::new(),
            };
            all.years.push(YearGrade {
                year: year.clone(),
                year_weighted_avg: parse_decimal(&cells[4]),
                gpa: Decimal::ZERO,
                semesters: vec![semester],
            });
            current_year = Some(year);
            continue;
        }

        if cells.len() == 3
            && let Some(term) = SemesterTerm::from_chinese(first)
        {
            let year = current_year
                .clone()
                .ok_or_else(|| AppError::upstream("历年成绩表格缺少学年信息"))?;
            let semester = SemesterGrade {
                year: year.clone(),
                term,
                weighted_avg: parse_decimal(&cells[1]),
                gpa: Decimal::ZERO,
                required_credits: parse_decimal(&cells[2]),
                total_credits: None,
                courses: Vec::new(),
            };
            let year_grade = all
                .years
                .iter_mut()
                .rev()
                .find(|entry| entry.year == year)
                .ok_or_else(|| AppError::upstream("历年成绩表格学年与学期不匹配"))?;
            year_grade.semesters.push(semester);
            continue;
        }

        if cells.len() >= 2 {
            match first {
                "总加权成绩" => {
                    all.total_weighted_avg = parse_decimal(&cells[1]);
                }
                "必修课总学分" => {
                    all.total_required_credits = parse_decimal(&cells[1]);
                }
                "公选课总学分" => {
                    all.total_elective_credits = parse_decimal(&cells[1]);
                }
                "总学分" => {
                    all.total_credits = parse_decimal(&cells[1]);
                }
                _ => {}
            }
        }
    }

    Ok(all)
}

/// 查询指定学年学期的成绩
pub async fn query_semester_grade(
    client: &HttpClient,
    jar: &mut CookieJar,
    year: u16,
    term: SemesterTerm,
) -> Result<SemesterGrade, AppError> {
    query_semester_grade_at(
        client,
        jar,
        MHUB_BASE_URL,
        CAS_SERVICE_LOGIN_URL,
        year,
        term,
    )
    .await
}

pub async fn query_semester_grade_at(
    client: &HttpClient,
    jar: &mut CookieJar,
    mhub_base_url: &str,
    cas_login_url: &str,
    year: u16,
    term: SemesterTerm,
) -> Result<SemesterGrade, AppError> {
    let path = format!("{SEMESTER_GRADE_PATH}?xn={year}&xq={}", term.code());
    let html = request_text(
        client,
        jar,
        mhub_base_url,
        cas_login_url,
        Method::GET,
        &path,
        None,
    )
    .await?;
    parse_semester_grade_html(&html, AcademicYear::from_start(year), term)
}

/// 查询指定学年的两个学期成绩
pub async fn query_year_grade(
    client: &HttpClient,
    jar: &mut CookieJar,
    year: u16,
) -> Result<YearGrade, AppError> {
    query_year_grade_at(client, jar, MHUB_BASE_URL, CAS_SERVICE_LOGIN_URL, year).await
}

pub async fn query_year_grade_at(
    client: &HttpClient,
    jar: &mut CookieJar,
    mhub_base_url: &str,
    cas_login_url: &str,
    year: u16,
) -> Result<YearGrade, AppError> {
    let first = query_semester_grade_at(
        client,
        jar,
        mhub_base_url,
        cas_login_url,
        year,
        SemesterTerm::First,
    )
    .await?;
    let second = query_semester_grade_at(
        client,
        jar,
        mhub_base_url,
        cas_login_url,
        year,
        SemesterTerm::Second,
    )
    .await?;
    let year_weighted_avg = weighted_semester_average([&first, &second].into_iter())
        .or_else(|| weighted_score(first.courses.iter().chain(second.courses.iter())));
    let gpa = aggregate_semester_gpa([&first, &second].into_iter());
    Ok(YearGrade {
        year: AcademicYear::from_start(year),
        year_weighted_avg,
        gpa,
        semesters: vec![first, second],
    })
}

/// 查询历年成绩汇总（不含课程明细）
pub async fn query_all_grades(
    client: &HttpClient,
    jar: &mut CookieJar,
) -> Result<AllGrades, AppError> {
    query_all_grades_at(client, jar, MHUB_BASE_URL, CAS_SERVICE_LOGIN_URL).await
}

pub async fn query_all_grades_at(
    client: &HttpClient,
    jar: &mut CookieJar,
    mhub_base_url: &str,
    cas_login_url: &str,
) -> Result<AllGrades, AppError> {
    let html = request_text(
        client,
        jar,
        mhub_base_url,
        cas_login_url,
        Method::GET,
        ALL_GRADES_PATH,
        None,
    )
    .await?;
    let mut all = parse_all_grades_html(&html)?;
    recalculate_all_gpas(&mut all);
    Ok(all)
}

/// 查询历年成绩并逐学期补充课程明细，用于精确计算总绩点
pub async fn query_all_grades_with_courses(
    client: &HttpClient,
    jar: &mut CookieJar,
) -> Result<AllGrades, AppError> {
    query_all_grades_with_courses_at(client, jar, MHUB_BASE_URL, CAS_SERVICE_LOGIN_URL).await
}

pub async fn query_all_grades_with_courses_at(
    client: &HttpClient,
    jar: &mut CookieJar,
    mhub_base_url: &str,
    cas_login_url: &str,
) -> Result<AllGrades, AppError> {
    let mut all = query_all_grades_at(client, jar, mhub_base_url, cas_login_url).await?;
    let targets: Vec<(usize, usize, u16, SemesterTerm)> = all
        .years
        .iter()
        .enumerate()
        .flat_map(|(year_index, year)| {
            year.semesters
                .iter()
                .enumerate()
                .map(move |(term_index, semester)| {
                    (year_index, term_index, year.year.start, semester.term)
                })
        })
        .collect();

    for (year_index, term_index, year, term) in targets {
        let Ok(detail) =
            query_semester_grade_at(client, jar, mhub_base_url, cas_login_url, year, term).await
        else {
            continue;
        };
        if let Some(semester) = all
            .years
            .get_mut(year_index)
            .and_then(|year_grade| year_grade.semesters.get_mut(term_index))
        {
            semester.courses = detail.courses;
            if semester.weighted_avg.is_none() {
                semester.weighted_avg = detail.weighted_avg;
            }
            if semester.required_credits.is_none() {
                semester.required_credits = detail.required_credits;
            }
            if semester.total_credits.is_none() {
                semester.total_credits = detail.total_credits;
            }
        }
    }

    recalculate_all_gpas(&mut all);
    Ok(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn decimal(text: &str) -> Decimal {
        Decimal::from_str(text).expect("解析金额")
    }

    #[test]
    fn calculates_gpa_by_school_rule() {
        assert_eq!(calculate_gpa(decimal("95")), decimal("5.0"));
        assert_eq!(calculate_gpa(decimal("100")), decimal("5.0"));
        assert_eq!(calculate_gpa(decimal("94")), decimal("4.9"));
        assert_eq!(calculate_gpa(decimal("90")), decimal("4.5"));
        assert_eq!(calculate_gpa(decimal("85")), decimal("4.0"));
        assert_eq!(calculate_gpa(decimal("80")), decimal("3.5"));
        assert_eq!(calculate_gpa(decimal("70")), decimal("2.5"));
        assert_eq!(calculate_gpa(decimal("60")), decimal("1.5"));
        assert_eq!(calculate_gpa(decimal("59")), decimal("0"));
    }

    #[test]
    fn calculates_weighted_gpa() {
        let courses = [
            CourseInfo {
                name: "数学".to_owned(),
                credits: Some(decimal("4")),
                grade: Score::parse("90"),
                gpa: None,
                remark: None,
            },
            CourseInfo {
                name: "英语".to_owned(),
                credits: Some(decimal("3")),
                grade: Score::parse("80"),
                gpa: None,
                remark: None,
            },
            CourseInfo {
                name: "物理".to_owned(),
                credits: Some(decimal("2")),
                grade: Score::parse("70"),
                gpa: None,
                remark: None,
            },
        ];
        assert_eq!(weighted_gpa(courses.iter()), decimal("3.72"));
    }

    #[test]
    fn parses_semester_grade_html() {
        let html = r#"
        <table>
          <thead><tr><th>课程名称</th><th>学分</th><th>成绩</th><th>备注</th></tr></thead>
          <tbody>
            <tr><td>测试课程甲</td><td>2.5</td><td>90</td><td></td></tr>
            <tr><td>测试课程乙</td><td>2.5</td><td>80</td><td>缓考</td></tr>
            <tr><th class="tigbg">加权排名成绩</th><th colspan="3">85.00</th></tr>
            <tr><th class="tigbg">必修课总学分</th><th colspan="3">5.00</th></tr>
            <tr><th class="tigbg">公选课总学分</th><th colspan="3">0</th></tr>
            <tr><th class="tigbg">总学分</th><th colspan="3">5</th></tr>
          </tbody>
        </table>
        "#;
        let grade =
            parse_semester_grade_html(html, AcademicYear::from_start(2026), SemesterTerm::First)
                .expect("解析学期成绩");

        assert_eq!(grade.year.to_string(), "2026 ～ 2027");
        assert_eq!(grade.term, SemesterTerm::First);
        assert_eq!(grade.courses.len(), 2);
        assert_eq!(grade.courses[0].name, "测试课程甲");
        assert_eq!(grade.courses[0].gpa, Some(decimal("4.5")));
        assert_eq!(grade.courses[1].remark.as_deref(), Some("缓考"));
        assert_eq!(grade.weighted_avg, Some(decimal("85.00")));
        assert_eq!(grade.required_credits, Some(decimal("5.00")));
        assert_eq!(grade.gpa, decimal("4.00"));
    }

    #[test]
    fn parses_all_grades_html() {
        let html = r#"
        <table>
          <thead><tr><th>学年</th><th>学期</th><th>学期加权</th><th>必修学分</th><th>学年加权</th></tr></thead>
          <tbody>
            <tr><td rowspan="2">2026 ～ 2027</td><td>第一学期</td><td>85.00</td><td>5.00</td><td rowspan="2">85.00</td></tr>
            <tr><td>第二学期</td><td>0</td><td>0</td></tr>
            <tr><td colspan="2">总加权成绩</td><td colspan="3">85.00</td></tr>
            <tr><td colspan="2">必修课总学分</td><td colspan="3">5.00</td></tr>
            <tr><td colspan="2">公选课总学分</td><td colspan="3">0</td></tr>
            <tr><td colspan="2">总学分</td><td colspan="3">5.00</td></tr>
          </tbody>
        </table>
        "#;
        let mut all = parse_all_grades_html(html).expect("解析历年成绩");
        recalculate_all_gpas(&mut all);

        assert_eq!(all.years.len(), 1);
        assert_eq!(all.years[0].year.to_string(), "2026 ～ 2027");
        assert_eq!(all.years[0].semesters.len(), 2);
        assert_eq!(all.years[0].year_weighted_avg, Some(decimal("85.00")));
        assert_eq!(all.total_weighted_avg, Some(decimal("85.00")));
        assert_eq!(all.years[0].semesters[0].gpa, decimal("4.00"));
        assert_eq!(all.years[0].gpa, decimal("4.00"));
        assert_eq!(all.gpa, decimal("4.00"));
    }

    #[test]
    fn derives_current_term_from_month() {
        let term = |month| {
            let date = Date::new(2026, month, 15).expect("构造日期");
            current_term(date)
        };
        assert_eq!(term(12), (2026, SemesterTerm::First));
        assert_eq!(term(9), (2026, SemesterTerm::First));
        assert_eq!(term(6), (2025, SemesterTerm::Second));
        assert_eq!(term(2), (2025, SemesterTerm::Second));
        assert_eq!(term(1), (2025, SemesterTerm::First));
    }

    #[test]
    fn parses_academic_year() {
        assert_eq!(
            AcademicYear::parse("2026 ～ 2027"),
            Some(AcademicYear::from_start(2026))
        );
        assert_eq!(AcademicYear::parse("无"), None);
    }
}
