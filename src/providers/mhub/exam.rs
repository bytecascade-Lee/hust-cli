//! mhub 考试信息接口

use std::fmt;

use clap::ValueEnum;
use jiff::civil::Date;
use reqwest::Method;
use serde::{Deserialize, Deserializer, Serialize};

use crate::auth::mhub::{CAS_SERVICE_LOGIN_URL, MHUB_BASE_URL};
use crate::common::semester::SemesterCode;
use crate::common::time::{civil_date, parse_date};
use crate::error::AppError;
use crate::providers::mhub::request_json;
use crate::state::cookies::CookieJar;
use crate::state::http::HttpClient;

const CURRENT_SEMESTER_PATH: &str = "/CommonController/xqOpthions";
const SEMESTER_LIST_PATH: &str = "/CommonController/getXqList";
const EXAM_LIST_PATH: &str = "/ksapController/getStuKsxx";
const EXAM_PAGE_SIZE: u32 = 100;

/// 考试类型
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum ExamType {
    /// 正常考试
    Normal,
    /// 补考/缓考
    Makeup,
}

impl ExamType {
    pub fn code(self) -> &'static str {
        match self {
            ExamType::Normal => "1",
            ExamType::Makeup => "0",
        }
    }
}

impl fmt::Display for ExamType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ExamType::Normal => f.write_str("正常考试"),
            ExamType::Makeup => f.write_str("补考"),
        }
    }
}

impl<'de> Deserialize<'de> for ExamType {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let code = String::deserialize(deserializer)?;
        match code.as_str() {
            "1" => Ok(ExamType::Normal),
            "0" => Ok(ExamType::Makeup),
            other => Err(serde::de::Error::custom(format!("未知的考试类型：{other}"))),
        }
    }
}

/// 考试时段
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExamPeriod {
    Morning,
    Afternoon,
    Evening,
}

impl fmt::Display for ExamPeriod {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ExamPeriod::Morning => f.write_str("上午"),
            ExamPeriod::Afternoon => f.write_str("下午"),
            ExamPeriod::Evening => f.write_str("晚上"),
        }
    }
}

/// 考试日期与时段
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExamDate {
    pub date: Date,
    pub period: Option<ExamPeriod>,
}

impl fmt::Display for ExamDate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.period {
            Some(period) => write!(f, "{} {period}", self.date),
            None => write!(f, "{}", self.date),
        }
    }
}

fn parse_exam_date(text: &str) -> Result<ExamDate, String> {
    let mut parts = text.split_whitespace();
    let date_text = parts.next().ok_or_else(|| "考试日期为空".to_owned())?;
    let date = parse_date(date_text).map_err(|e| format!("无效的考试日期 `{text}`：{e}"))?;
    let rest: Vec<&str> = parts.collect();
    let period = match rest.as_slice() {
        [] => None,
        ["AM"] | ["上午"] => Some(ExamPeriod::Morning),
        ["PM"] | ["下午"] => Some(ExamPeriod::Afternoon),
        ["EVENING"] | ["晚上"] => Some(ExamPeriod::Evening),
        _ => return Err(format!("无法识别的考试时间 `{text}`")),
    };
    Ok(ExamDate { date, period })
}

fn deserialize_exam_date<'de, D>(deserializer: D) -> Result<ExamDate, D::Error>
where
    D: Deserializer<'de>,
{
    let text = String::deserialize(deserializer)?;
    parse_exam_date(&text).map_err(serde::de::Error::custom)
}

/// 考试记录
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Exam {
    #[serde(rename = "KCMC")]
    pub course_name: String,

    #[serde(rename = "KSRQ", deserialize_with = "deserialize_exam_date")]
    pub exam_date: ExamDate,

    #[serde(rename = "JSMC", default)]
    pub classroom: Option<String>,

    #[serde(rename = "KSLX")]
    pub exam_type: ExamType,

    #[serde(rename = "DWMC", default)]
    pub department: Option<String>,

    #[serde(rename = "XQMC", default)]
    pub semester_name: Option<String>,

    #[serde(rename = "XQH")]
    pub semester_code: SemesterCode,

    #[serde(rename = "SFID", default)]
    pub student_id: Option<String>,

    #[serde(rename = "XM", default)]
    pub student_name: Option<String>,
}

/// 学期信息
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Semester {
    #[serde(rename = "XQH")]
    pub code: SemesterCode,

    #[serde(rename = "XQMC")]
    pub name: String,

    #[serde(rename = "JDXQMC", default)]
    pub short_name: Option<String>,

    #[serde(rename = "QSRQ", deserialize_with = "civil_date::deserialize")]
    pub start_date: Date,

    #[serde(rename = "JSRQ", deserialize_with = "civil_date::deserialize")]
    pub end_date: Date,
}

#[derive(Debug, Deserialize)]
struct CurrentSemesterResponse {
    #[serde(rename = "xqOptions")]
    xq_options: Semester,
}

#[derive(Debug, Serialize)]
struct QueryRequest<'a> {
    #[serde(rename = "pageIndex")]
    page_index: u32,
    #[serde(rename = "pageSize")]
    page_size: u32,
    #[serde(rename = "kslx")]
    kslx: &'a str,
    #[serde(rename = "kcmc")]
    kcmc: &'a str,
    #[serde(rename = "xqh")]
    xqh: &'a str,
}

#[derive(Debug, Deserialize)]
struct ExamListResponse {
    #[serde(default)]
    list: Vec<Exam>,
}

/// 查询当前学期
pub async fn fetch_current_semester(
    client: &HttpClient,
    jar: &mut CookieJar,
) -> Result<Semester, AppError> {
    fetch_current_semester_at(client, jar, MHUB_BASE_URL, CAS_SERVICE_LOGIN_URL).await
}

pub async fn fetch_current_semester_at(
    client: &HttpClient,
    jar: &mut CookieJar,
    mhub_base_url: &str,
    cas_login_url: &str,
) -> Result<Semester, AppError> {
    let response: CurrentSemesterResponse = request_json(
        client,
        jar,
        mhub_base_url,
        cas_login_url,
        Method::GET,
        CURRENT_SEMESTER_PATH,
        None,
    )
    .await?;
    Ok(response.xq_options)
}

/// 查询可用学期列表
pub async fn fetch_semesters(
    client: &HttpClient,
    jar: &mut CookieJar,
) -> Result<Vec<Semester>, AppError> {
    fetch_semesters_at(client, jar, MHUB_BASE_URL, CAS_SERVICE_LOGIN_URL).await
}

pub async fn fetch_semesters_at(
    client: &HttpClient,
    jar: &mut CookieJar,
    mhub_base_url: &str,
    cas_login_url: &str,
) -> Result<Vec<Semester>, AppError> {
    request_json(
        client,
        jar,
        mhub_base_url,
        cas_login_url,
        Method::GET,
        SEMESTER_LIST_PATH,
        None,
    )
    .await
}

/// 查询指定学期的考试安排
pub async fn query_exams(
    client: &HttpClient,
    jar: &mut CookieJar,
    semester: &SemesterCode,
    course: Option<&str>,
    exam_type: ExamType,
) -> Result<Vec<Exam>, AppError> {
    query_exams_at(
        client,
        jar,
        MHUB_BASE_URL,
        CAS_SERVICE_LOGIN_URL,
        semester,
        course,
        exam_type,
    )
    .await
}

pub async fn query_exams_at(
    client: &HttpClient,
    jar: &mut CookieJar,
    mhub_base_url: &str,
    cas_login_url: &str,
    semester: &SemesterCode,
    course: Option<&str>,
    exam_type: ExamType,
) -> Result<Vec<Exam>, AppError> {
    let request = QueryRequest {
        page_index: 1,
        page_size: EXAM_PAGE_SIZE,
        kslx: exam_type.code(),
        kcmc: course.unwrap_or_default(),
        xqh: semester.as_str(),
    };
    let body = serde_json::to_string(&request)
        .map_err(|e| AppError::other(format!("序列化考试查询请求失败：{e}")))?;
    let response: ExamListResponse = request_json(
        client,
        jar,
        mhub_base_url,
        cas_login_url,
        Method::POST,
        EXAM_LIST_PATH,
        Some(&body),
    )
    .await?;
    Ok(response.list)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_exam_dates() {
        let am = parse_exam_date("2026-05-30 AM").expect("解析上午考试");
        assert_eq!(am.date.to_string(), "2026-05-30");
        assert_eq!(am.period, Some(ExamPeriod::Morning));
        assert_eq!(am.to_string(), "2026-05-30 上午");

        let evening = parse_exam_date("2026-11-01 晚上").expect("解析晚上考试");
        assert_eq!(evening.period, Some(ExamPeriod::Evening));
        assert_eq!(evening.to_string(), "2026-11-01 晚上");

        let plain = parse_exam_date("2026-11-14 ").expect("解析无时段考试");
        assert_eq!(plain.period, None);
        assert_eq!(plain.to_string(), "2026-11-14");

        assert!(parse_exam_date("2026-05-30 14:00").is_err());
        assert!(parse_exam_date("2026/05/30").is_err());
    }

    #[test]
    fn deserializes_exam_payload() {
        let payload = r#"{
            "KSRQ": "2026-05-30 AM",
            "SCHEDULEID": "1",
            "XQMC": "2025-2026学年第2学期",
            "SFID": "U000000001",
            "DWMC": "示例学院",
            "KCMC": "高等数学",
            "XQH": "20252",
            "XM": "张三",
            "KSLX": "1",
            "JSMC": "示例楼101",
            "ZHSKZC": 12
        }"#;
        let exam: Exam = serde_json::from_str(payload).expect("反序列化考试");
        assert_eq!(exam.course_name, "高等数学");
        assert_eq!(exam.exam_date.to_string(), "2026-05-30 上午");
        assert_eq!(exam.exam_type, ExamType::Normal);
        assert_eq!(exam.semester_code.as_str(), "20252");
        assert_eq!(exam.classroom.as_deref(), Some("示例楼101"));
    }

    #[test]
    fn deserializes_semester_list() {
        let payload = r#"[{
            "XQMC": "2025-2026学年第2学期",
            "QSRQ": "2026-02-17",
            "JDXQMC": "25-26-2",
            "JSRQ": "2026-06-28",
            "XQH": "20252"
        }]"#;
        let semesters: Vec<Semester> = serde_json::from_str(payload).expect("反序列化学期");
        assert_eq!(semesters.len(), 1);
        assert_eq!(semesters[0].code.as_str(), "20252");
        assert_eq!(semesters[0].start_date.to_string(), "2026-02-17");
        assert_eq!(semesters[0].end_date.to_string(), "2026-06-28");
    }

    #[test]
    fn exam_type_maps_codes_and_names() {
        assert_eq!(ExamType::Normal.code(), "1");
        assert_eq!(ExamType::Makeup.code(), "0");
        assert_eq!(ExamType::Normal.to_string(), "正常考试");
        assert_eq!(ExamType::Makeup.to_string(), "补考");
    }
}
