//! hubs 课表接口

use jiff::civil::Date;
use serde::{Deserialize, Deserializer};

use crate::auth::hubs::HUBS_BASE_URL;
use crate::common::semester::SemesterCode;
use crate::common::time::parse_date;
use crate::error::AppError;
use crate::providers::hubs::get_json;
use crate::state::cookies::CookieJar;
use crate::state::http::HttpClient;

const CURRENT_SEMESTER_PATH: &str = "/schedule/getCurrentXq";
const WEEK_INFO_PATH: &str = "/schedule/selectZzc";
const SCHEDULE_BY_DATE_PATH: &str = "/schedule/getStudentScheduleByDate";
const SCHEDULE_BY_WEEK_PATH: &str = "/schedule/getStudentScheduleByzc";
const SCHEDULE_BY_SEMESTER_PATH: &str = "/schedule/getStudentScheduleByXqh";

/// 星期
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Weekday {
    Monday,
    Tuesday,
    Wednesday,
    Thursday,
    Friday,
    Saturday,
    Sunday,
}

impl Weekday {
    pub const ALL: [Weekday; 7] = [
        Weekday::Monday,
        Weekday::Tuesday,
        Weekday::Wednesday,
        Weekday::Thursday,
        Weekday::Friday,
        Weekday::Saturday,
        Weekday::Sunday,
    ];

    pub fn from_code(value: &str) -> Option<Self> {
        match value.trim() {
            "1" | "MONDAY" => Some(Weekday::Monday),
            "2" | "TUESDAY" => Some(Weekday::Tuesday),
            "3" | "WEDNESDAY" => Some(Weekday::Wednesday),
            "4" | "THURSDAY" => Some(Weekday::Thursday),
            "5" | "FRIDAY" => Some(Weekday::Friday),
            "6" | "SATURDAY" => Some(Weekday::Saturday),
            "7" | "SUNDAY" => Some(Weekday::Sunday),
            _ => None,
        }
    }

    pub fn chinese(self) -> &'static str {
        match self {
            Weekday::Monday => "周一",
            Weekday::Tuesday => "周二",
            Weekday::Wednesday => "周三",
            Weekday::Thursday => "周四",
            Weekday::Friday => "周五",
            Weekday::Saturday => "周六",
            Weekday::Sunday => "周日",
        }
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum StringOrNumber {
    String(String),
    Number(u64),
}

impl StringOrNumber {
    fn into_text(self) -> String {
        match self {
            StringOrNumber::String(text) => text,
            StringOrNumber::Number(number) => number.to_string(),
        }
    }
}

fn deserialize_weekday<'de, D>(deserializer: D) -> Result<Weekday, D::Error>
where
    D: Deserializer<'de>,
{
    let text = StringOrNumber::deserialize(deserializer)?.into_text();
    Weekday::from_code(&text).ok_or_else(|| serde::de::Error::custom(format!("无效的星期：{text}")))
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Boolish {
    Bool(bool),
    Number(u64),
    String(String),
    Null,
}

fn deserialize_boolish<'de, D>(deserializer: D) -> Result<bool, D::Error>
where
    D: Deserializer<'de>,
{
    match Boolish::deserialize(deserializer)? {
        Boolish::Bool(value) => Ok(value),
        Boolish::Number(value) => Ok(value != 0),
        Boolish::String(text) => match text.trim() {
            "" | "0" | "false" | "否" => Ok(false),
            "1" | "true" | "是" => Ok(true),
            other => other
                .parse::<u64>()
                .map(|value| value != 0)
                .map_err(|_| serde::de::Error::custom(format!("无效的布尔值：{text}"))),
        },
        Boolish::Null => Ok(false),
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Numberish {
    Number(u64),
    String(String),
    Null,
}

fn deserialize_u32_flexible<'de, D>(deserializer: D) -> Result<u32, D::Error>
where
    D: Deserializer<'de>,
{
    match Numberish::deserialize(deserializer)? {
        Numberish::Number(number) => u32::try_from(number)
            .map_err(|_| serde::de::Error::custom(format!("数值超出范围：{number}"))),
        Numberish::String(text) => {
            let trimmed = text.trim();
            if trimmed.is_empty() {
                return Ok(0);
            }
            trimmed
                .parse::<u32>()
                .map_err(|_| serde::de::Error::custom(format!("无效的数字：{text}")))
        }
        Numberish::Null => Ok(0),
    }
}

fn parse_schedule_date(text: &str) -> Result<Date, String> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Err("日期为空".to_owned());
    }
    let first = trimmed.split_whitespace().next().unwrap_or(trimmed);
    parse_date(first)
        .or_else(|_| parse_date(&first.replace('/', "-")))
        .map_err(|e| format!("无法解析日期 `{text}`：{e}"))
}

fn deserialize_date<'de, D>(deserializer: D) -> Result<Date, D::Error>
where
    D: Deserializer<'de>,
{
    let text = String::deserialize(deserializer)?;
    parse_schedule_date(&text).map_err(serde::de::Error::custom)
}

/// 当前学期
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct CurrentSemester {
    #[serde(rename = "XQMC")]
    pub name: String,

    #[serde(rename = "QSRQ", deserialize_with = "deserialize_date")]
    pub start_date: Date,

    #[serde(rename = "JSRQ", deserialize_with = "deserialize_date")]
    pub end_date: Date,

    #[serde(rename = "XQH")]
    pub code: SemesterCode,
}

/// 某一周的日期范围
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct WeekRange {
    #[serde(rename = "KS", deserialize_with = "deserialize_date")]
    pub start_date: Date,

    #[serde(rename = "JS", deserialize_with = "deserialize_date")]
    pub end_date: Date,

    #[serde(rename = "ZC", default, deserialize_with = "deserialize_u32_flexible")]
    pub week: u32,
}

/// 当前周信息
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct WeekInfo {
    #[serde(rename = "SFFJ", default, deserialize_with = "deserialize_boolish")]
    pub is_holiday: bool,

    #[serde(rename = "ZZC", default, deserialize_with = "deserialize_u32_flexible")]
    pub total_weeks: u32,

    #[serde(rename = "ZCFW", default)]
    pub week_ranges: Vec<WeekRange>,

    #[serde(rename = "DQXQ")]
    pub current_semester: CurrentSemester,

    #[serde(
        rename = "DQZC",
        default,
        deserialize_with = "deserialize_u32_flexible"
    )]
    pub current_week: u32,
}

/// 单日 / 单周课表中的课程
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Course {
    #[serde(rename = "KCMC")]
    pub course_name: String,

    #[serde(rename = "JC", default)]
    pub section: String,

    #[serde(rename = "JSMC", default)]
    pub classroom: Option<String>,

    #[serde(rename = "JGXM", default)]
    pub teacher: Option<String>,

    #[serde(rename = "QZZC", default)]
    pub week_range: Option<String>,

    #[serde(rename = "SKXS", default)]
    pub teaching_mode: Option<String>,

    #[serde(rename = "XQ", deserialize_with = "deserialize_weekday")]
    pub weekday: Weekday,
}

/// 整学期课表中的单日课程
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct DaySchedule {
    #[serde(rename = "KCMC")]
    pub course_name: String,

    #[serde(rename = "JC", default)]
    pub section: String,

    #[serde(rename = "JSMC", default)]
    pub classroom: Option<String>,
}

/// 整学期课表中的一周
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct SemesterWeek {
    #[serde(rename = "ZC", default, deserialize_with = "deserialize_u32_flexible")]
    pub week: u32,

    #[serde(rename = "KS", deserialize_with = "deserialize_date")]
    pub start_date: Date,

    #[serde(rename = "JS", deserialize_with = "deserialize_date")]
    pub end_date: Date,

    #[serde(rename = "MONDAY", default)]
    pub monday: Vec<DaySchedule>,

    #[serde(rename = "TUESDAY", default)]
    pub tuesday: Vec<DaySchedule>,

    #[serde(rename = "WEDNESDAY", default)]
    pub wednesday: Vec<DaySchedule>,

    #[serde(rename = "THURSDAY", default)]
    pub thursday: Vec<DaySchedule>,

    #[serde(rename = "FRIDAY", default)]
    pub friday: Vec<DaySchedule>,

    #[serde(rename = "SATURDAY", default)]
    pub saturday: Vec<DaySchedule>,

    #[serde(rename = "SUNDAY", default)]
    pub sunday: Vec<DaySchedule>,
}

impl SemesterWeek {
    pub fn days(&self) -> [(Weekday, &[DaySchedule]); 7] {
        [
            (Weekday::Monday, &self.monday),
            (Weekday::Tuesday, &self.tuesday),
            (Weekday::Wednesday, &self.wednesday),
            (Weekday::Thursday, &self.thursday),
            (Weekday::Friday, &self.friday),
            (Weekday::Saturday, &self.saturday),
            (Weekday::Sunday, &self.sunday),
        ]
    }
}

/// 查询当前学期
pub async fn fetch_current_semester(
    client: &HttpClient,
    jar: &mut CookieJar,
) -> Result<CurrentSemester, AppError> {
    fetch_current_semester_at(client, jar, HUBS_BASE_URL).await
}

pub async fn fetch_current_semester_at(
    client: &HttpClient,
    jar: &mut CookieJar,
    hubs_base_url: &str,
) -> Result<CurrentSemester, AppError> {
    get_json(client, jar, hubs_base_url, CURRENT_SEMESTER_PATH, &[]).await
}

/// 查询指定日期所在周的信息
pub async fn fetch_week_info(
    client: &HttpClient,
    jar: &mut CookieJar,
    date: Date,
) -> Result<WeekInfo, AppError> {
    fetch_week_info_at(client, jar, HUBS_BASE_URL, date).await
}

pub async fn fetch_week_info_at(
    client: &HttpClient,
    jar: &mut CookieJar,
    hubs_base_url: &str,
    date: Date,
) -> Result<WeekInfo, AppError> {
    let date_text = date.to_string();
    get_json(
        client,
        jar,
        hubs_base_url,
        WEEK_INFO_PATH,
        &[("dateTime", date_text.as_str())],
    )
    .await
}

/// 查询指定日期的课表
pub async fn fetch_schedule_by_date(
    client: &HttpClient,
    jar: &mut CookieJar,
    date: Date,
) -> Result<Vec<Course>, AppError> {
    fetch_schedule_by_date_at(client, jar, HUBS_BASE_URL, date).await
}

pub async fn fetch_schedule_by_date_at(
    client: &HttpClient,
    jar: &mut CookieJar,
    hubs_base_url: &str,
    date: Date,
) -> Result<Vec<Course>, AppError> {
    let date_text = date.to_string();
    get_json(
        client,
        jar,
        hubs_base_url,
        SCHEDULE_BY_DATE_PATH,
        &[("DATE", date_text.as_str())],
    )
    .await
}

/// 查询指定学期某一周的课表
pub async fn fetch_schedule_by_week(
    client: &HttpClient,
    jar: &mut CookieJar,
    semester: &SemesterCode,
    week: u32,
) -> Result<Vec<Course>, AppError> {
    fetch_schedule_by_week_at(client, jar, HUBS_BASE_URL, semester, week).await
}

pub async fn fetch_schedule_by_week_at(
    client: &HttpClient,
    jar: &mut CookieJar,
    hubs_base_url: &str,
    semester: &SemesterCode,
    week: u32,
) -> Result<Vec<Course>, AppError> {
    let week_text = week.to_string();
    get_json(
        client,
        jar,
        hubs_base_url,
        SCHEDULE_BY_WEEK_PATH,
        &[("XQH", semester.as_str()), ("ZC", week_text.as_str())],
    )
    .await
}

/// 查询指定学期的完整课表
pub async fn fetch_schedule_by_semester(
    client: &HttpClient,
    jar: &mut CookieJar,
    semester: &SemesterCode,
) -> Result<Vec<SemesterWeek>, AppError> {
    fetch_schedule_by_semester_at(client, jar, HUBS_BASE_URL, semester).await
}

pub async fn fetch_schedule_by_semester_at(
    client: &HttpClient,
    jar: &mut CookieJar,
    hubs_base_url: &str,
    semester: &SemesterCode,
) -> Result<Vec<SemesterWeek>, AppError> {
    get_json(
        client,
        jar,
        hubs_base_url,
        SCHEDULE_BY_SEMESTER_PATH,
        &[("XQH", semester.as_str())],
    )
    .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_weekday_codes_and_names() {
        assert_eq!(Weekday::from_code("1"), Some(Weekday::Monday));
        assert_eq!(Weekday::from_code("7"), Some(Weekday::Sunday));
        assert_eq!(Weekday::from_code("MONDAY"), Some(Weekday::Monday));
        assert_eq!(Weekday::from_code("0"), None);
        assert_eq!(Weekday::Friday.chinese(), "周五");
    }

    #[test]
    fn parses_week_info_payload() {
        let payload = r#"{
            "SFFJ": "0",
            "ZZC": 20,
            "ZCFW": [{"KS": "2026-09-01", "JS": "2026-09-07", "ZC": 1}],
            "DQXQ": {
                "QMKSZC": 18,
                "XQMC": "2026年秋季",
                "QSRQ": "2026-08-31",
                "JSRQ": "2027-01-16",
                "XQH": "20261"
            },
            "DQZC": "16"
        }"#;
        let info: WeekInfo = serde_json::from_str(payload).expect("反序列化周信息");
        assert!(!info.is_holiday);
        assert_eq!(info.total_weeks, 20);
        assert_eq!(info.current_week, 16);
        assert_eq!(info.current_semester.code.as_str(), "20261");
        assert_eq!(info.week_ranges[0].week, 1);
    }

    #[test]
    fn parses_course_payload() {
        let payload = r#"[{
            "JC": "1-2",
            "KCMC": "高等数学",
            "JSMC": "示例楼101",
            "JGXM": "张三",
            "QZZC": "1-16周",
            "SKXS": "线下",
            "XQ": "1"
        }]"#;
        let courses: Vec<Course> = serde_json::from_str(payload).expect("反序列化课程");
        assert_eq!(courses.len(), 1);
        assert_eq!(courses[0].weekday, Weekday::Monday);
        assert_eq!(courses[0].course_name, "高等数学");
    }

    #[test]
    fn parses_semester_schedule_payload() {
        let payload = r#"[{
            "ZC": 1,
            "KS": "2026-09-01",
            "JS": "2026-09-07",
            "MONDAY": [{"JC": "1-2", "KCMC": "高等数学", "JSMC": "示例楼101"}],
            "TUESDAY": [],
            "WEDNESDAY": [],
            "THURSDAY": [],
            "FRIDAY": [],
            "SATURDAY": [],
            "SUNDAY": []
        }]"#;
        let weeks: Vec<SemesterWeek> = serde_json::from_str(payload).expect("反序列化学期课表");
        assert_eq!(weeks.len(), 1);
        assert_eq!(weeks[0].week, 1);
        let days = weeks[0].days();
        assert_eq!(days[0].0, Weekday::Monday);
        assert_eq!(days[0].1.len(), 1);
    }
}
