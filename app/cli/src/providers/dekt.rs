//! dekt.hust.edu.cn 第二课堂成绩单接口

use serde::Deserialize;

use crate::auth::dekt::{self as dekt_auth, CAS_SERVICE_LOGIN_URL, DEKT_BASE_URL};
use crate::error::AppError;
use crate::providers::site::{AuthFailurePolicy, HtmlAuth, SiteAuth, SiteClient, SiteSpec};
use crate::state::cookies::CookieJar;
use crate::state::http::HttpClient;

const TRANSCRIPT_PATH: &str = "/2ke-backend/student_activity/my_transcript";
const JSON_ACCEPT: &str = "application/json, text/plain, */*";
const AUTH_FAILURE_MARKERS: &[&str] = &["\"code\":401", "\"code\": 401"];

/// 第二课堂成绩单
#[derive(Debug, Clone, PartialEq)]
pub struct Transcript {
    pub summary: TranscriptSummary,
    pub activities: Vec<TranscriptActivity>,
}

/// 成绩单汇总
#[derive(Debug, Clone, PartialEq)]
pub struct TranscriptSummary {
    pub study_hours: Option<f64>,
    pub volunteer_hours: Option<f64>,
}

/// 一条参与的活动记录
#[derive(Debug, Clone, PartialEq)]
pub struct TranscriptActivity {
    pub name: String,
    pub category: Option<String>,
    pub start_time: Option<String>,
    pub end_time: Option<String>,
    pub study_hour: Option<f64>,
    pub volunteer_hours: Option<f64>,
}

#[derive(Debug, Deserialize)]
struct TranscriptResponse {
    code: i32,

    #[serde(default)]
    msg: Option<String>,

    #[serde(default)]
    data: Option<TranscriptData>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct TranscriptData {
    #[serde(default)]
    summary: SummaryData,

    #[serde(default)]
    regular_activity_records: Vec<ActivityData>,

    #[serde(default)]
    volunteer_activity_records: Vec<ActivityData>,
}

#[derive(Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SummaryData {
    study_hours: Option<f64>,
    volunteer_hours: Option<f64>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct ActivityData {
    #[serde(default)]
    activity_name: String,
    activity_type: Option<String>,
    activity_start_time: Option<String>,
    activity_end_time: Option<String>,
    study_hour: Option<f64>,
    volunteer_hours: Option<f64>,
}

impl ActivityData {
    fn into_activity(self) -> TranscriptActivity {
        TranscriptActivity {
            name: self.activity_name.trim().to_owned(),
            category: trim_optional(self.activity_type),
            start_time: trim_optional(self.activity_start_time),
            end_time: trim_optional(self.activity_end_time),
            study_hour: self.study_hour,
            volunteer_hours: self.volunteer_hours,
        }
    }
}

/// 创建第二课堂站点客户端
pub fn site<'a>(client: &'a HttpClient, jar: &'a mut CookieJar) -> SiteClient<'a> {
    site_with(client, jar, DEKT_BASE_URL, CAS_SERVICE_LOGIN_URL)
}

/// 创建指定地址的第二课堂站点客户端，供测试与自定义入口使用
pub fn site_with<'a>(
    client: &'a HttpClient,
    jar: &'a mut CookieJar,
    base_url: &str,
    cas_login_url: &str,
) -> SiteClient<'a> {
    SiteClient::new(
        client,
        jar,
        SiteSpec::new(
            "第二课堂",
            base_url,
            cas_login_url,
            SiteAuth::Dekt,
            AuthFailurePolicy {
                html: HtmlAuth::Contains(AUTH_FAILURE_MARKERS),
                empty: false,
            },
        )
        .with_default_headers([("Accept", JSON_ACCEPT)])
        .with_header_builder(dekt_headers),
    )
}

fn dekt_headers(spec: &SiteSpec, jar: &CookieJar) -> Vec<(String, String)> {
    match dekt_auth::session_token(jar, &spec.base_url) {
        Some(token) => vec![("Authorization".to_owned(), token)],
        None => Vec::new(),
    }
}

/// 查询第二课堂成绩单
pub async fn fetch_transcript(site: &mut SiteClient<'_>) -> Result<Transcript, AppError> {
    let response: TranscriptResponse = site.get_json(TRANSCRIPT_PATH, &[], &[]).await?;
    parse_transcript(response)
}

fn parse_transcript(response: TranscriptResponse) -> Result<Transcript, AppError> {
    if response.code != 0 {
        let message = response
            .msg
            .filter(|text| !text.trim().is_empty())
            .unwrap_or_else(|| "未知错误".to_owned());
        return Err(AppError::upstream(format!(
            "第二课堂成绩单接口返回业务码 {}：{message}",
            response.code
        )));
    }

    let data = response
        .data
        .ok_or_else(|| AppError::upstream("第二课堂成绩单接口缺少 data 字段"))?;
    let summary = TranscriptSummary {
        study_hours: data.summary.study_hours,
        volunteer_hours: data.summary.volunteer_hours,
    };
    let activities = data
        .regular_activity_records
        .into_iter()
        .chain(data.volunteer_activity_records)
        .map(ActivityData::into_activity)
        .collect();
    Ok(Transcript {
        summary,
        activities,
    })
}

fn trim_optional(value: Option<String>) -> Option<String> {
    value
        .map(|text| text.trim().to_owned())
        .filter(|text| !text.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_transcript_and_merges_activity_records() {
        let payload = r#"{
            "code": 0,
            "msg": "OK",
            "data": {
                "student": {"xm": "示例学生"},
                "summary": {"studyHours": 10.5, "volunteerHours": 6.5},
                "regularActivityRecords": [{
                    "activityName": " 示例活动甲 ",
                    "activityType": "思想成长",
                    "activityStartTime": "2001-02-03 04:05",
                    "activityEndTime": "2001-02-03 06:07",
                    "studyHour": 4.0,
                    "volunteerHours": null
                }],
                "volunteerActivityRecords": [{
                    "activityName": "示例志愿活动乙",
                    "activityType": "志愿公益",
                    "activityStartTime": "2001-03-04 05:06",
                    "activityEndTime": "2001-03-05 07:08",
                    "studyHour": 6.5,
                    "volunteerHours": 6.5
                }]
            }
        }"#;
        let transcript = parse_transcript(serde_json::from_str(payload).expect("反序列化测试载荷"))
            .expect("解析成绩单");
        assert_eq!(
            transcript.summary,
            TranscriptSummary {
                study_hours: Some(10.5),
                volunteer_hours: Some(6.5),
            }
        );
        assert_eq!(transcript.activities.len(), 2);
        assert_eq!(transcript.activities[0].name, "示例活动甲");
        assert_eq!(
            transcript.activities[0].category.as_deref(),
            Some("思想成长")
        );
        assert_eq!(transcript.activities[0].study_hour, Some(4.0));
        assert_eq!(transcript.activities[0].volunteer_hours, None);
        assert_eq!(transcript.activities[1].name, "示例志愿活动乙");
        assert_eq!(
            transcript.activities[1].category.as_deref(),
            Some("志愿公益")
        );
        assert_eq!(transcript.activities[1].volunteer_hours, Some(6.5));
    }

    #[test]
    fn rejects_non_zero_business_code() {
        let payload = r#"{"code": 500, "msg": "示例错误", "data": null}"#;
        let err = parse_transcript(serde_json::from_str(payload).expect("反序列化测试载荷"))
            .expect_err("应当失败");
        assert!(
            err.message().contains("业务码 500：示例错误"),
            "{}",
            err.message()
        );
    }

    #[test]
    fn rejects_missing_data() {
        let payload = r#"{"code": 0, "msg": "OK"}"#;
        let err = parse_transcript(serde_json::from_str(payload).expect("反序列化测试载荷"))
            .expect_err("应当失败");
        assert!(
            err.message().contains("缺少 data 字段"),
            "{}",
            err.message()
        );
    }
}
