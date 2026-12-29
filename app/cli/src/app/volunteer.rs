//! volunteer 命令处理

use std::path::Path;

use serde::Serialize;

use crate::app::format;
use crate::app::session::Session;
use crate::cli::volunteer::VolunteerArgs;
use crate::error::AppError;
use crate::output::{Hint, HintLevel, Output, Table, Type};
use crate::providers::dekt::{self, Transcript, TranscriptActivity, TranscriptSummary};

/// 第二课堂汇总
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TranscriptSummaryData {
    pub study_hours: Option<f64>,
    pub volunteer_hours: Option<f64>,
}

impl From<&TranscriptSummary> for TranscriptSummaryData {
    fn from(summary: &TranscriptSummary) -> Self {
        Self {
            study_hours: summary.study_hours,
            volunteer_hours: summary.volunteer_hours,
        }
    }
}

/// 第二课堂活动
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TranscriptActivityData {
    pub name: String,
    pub category: Option<String>,
    pub start_time: Option<String>,
    pub end_time: Option<String>,
    pub study_hour: Option<f64>,
    pub volunteer_hours: Option<f64>,
}

impl From<&TranscriptActivity> for TranscriptActivityData {
    fn from(activity: &TranscriptActivity) -> Self {
        Self {
            name: activity.name.clone(),
            category: activity.category.clone(),
            start_time: activity.start_time.clone(),
            end_time: activity.end_time.clone(),
            study_hour: activity.study_hour,
            volunteer_hours: activity.volunteer_hours,
        }
    }
}

/// 第二课堂成绩单
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct VolunteerTranscriptData {
    pub summary: TranscriptSummaryData,
    pub activities: Vec<TranscriptActivityData>,
}

impl From<&Transcript> for VolunteerTranscriptData {
    fn from(transcript: &Transcript) -> Self {
        Self {
            summary: TranscriptSummaryData::from(&transcript.summary),
            activities: transcript
                .activities
                .iter()
                .map(TranscriptActivityData::from)
                .collect(),
        }
    }
}

pub async fn run(_args: VolunteerArgs, dump_dir: Option<&Path>) -> Result<Output, AppError> {
    let mut session = Session::open(dump_dir)?;
    let transcript = {
        let mut site = dekt::site(&session.http, &mut session.cookies);
        dekt::fetch_transcript(&mut site).await?
    };
    session.finish()?;
    let data = VolunteerTranscriptData::from(&transcript);
    Output::new(&data, &data)
}

fn format_hours(value: Option<f64>) -> String {
    match value {
        Some(value) if value.fract().abs() < f64::EPSILON => format!("{}", value as i64),
        Some(value) => format!("{value}"),
        None => "-".to_owned(),
    }
}

fn format_time_range(start: Option<&str>, end: Option<&str>) -> String {
    let start = start.map(str::trim).filter(|text| !text.is_empty());
    let end = end.map(str::trim).filter(|text| !text.is_empty());
    match (start, end) {
        (Some(start), Some(end)) => {
            if start.as_bytes().get(10) == Some(&b' ')
                && end.as_bytes().get(10) == Some(&b' ')
                && start.get(..10) == end.get(..10)
                && let Some(end_time) = end.get(11..)
            {
                return format!("{start}~{end_time}");
            }
            format!("{start} ~ {end}")
        }
        (Some(start), None) => start.to_owned(),
        (None, Some(end)) => end.to_owned(),
        (None, None) => "-".to_owned(),
    }
}

fn activity_row(activity: &TranscriptActivityData) -> Vec<String> {
    vec![
        format::non_empty_or_dash(Some(activity.name.as_str())),
        format::non_empty_or_dash(activity.category.as_deref()),
        format_time_range(activity.start_time.as_deref(), activity.end_time.as_deref()),
        format_hours(activity.study_hour),
        format_hours(activity.volunteer_hours),
    ]
}

impl From<&VolunteerTranscriptData> for Type {
    fn from(transcript: &VolunteerTranscriptData) -> Self {
        let summary = format!(
            "志愿时 {} · 学时 {}",
            format_hours(transcript.summary.volunteer_hours),
            format_hours(transcript.summary.study_hours),
        );
        if transcript.activities.is_empty() {
            return Hint::new(
                HintLevel::Info,
                format!("第二课堂成绩单 · {summary} · 暂无活动记录。"),
            )
            .into();
        }

        let mut table = Table::new(
            format!("第二课堂成绩单 · {summary}"),
            ["活动", "类别", "时间", "学时", "志愿时"],
        )
        .index(1);
        for activity in &transcript.activities {
            table.push_row(activity_row(activity));
        }
        table.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::output::{Render, Theme};
    use crate::providers::dekt::{TranscriptActivity, TranscriptSummary};

    fn sample_activity(
        name: &str,
        category: &str,
        start: &str,
        end: &str,
        study: Option<f64>,
        volunteer: Option<f64>,
    ) -> TranscriptActivity {
        TranscriptActivity {
            name: name.to_owned(),
            category: Some(category.to_owned()),
            start_time: Some(start.to_owned()),
            end_time: Some(end.to_owned()),
            study_hour: study,
            volunteer_hours: volunteer,
        }
    }

    fn sample_transcript() -> Transcript {
        Transcript {
            summary: TranscriptSummary {
                study_hours: Some(10.5),
                volunteer_hours: Some(6.5),
            },
            activities: vec![
                sample_activity(
                    "示例活动甲",
                    "思想成长",
                    "2001-02-03 04:05",
                    "2001-02-03 06:07",
                    Some(4.0),
                    None,
                ),
                sample_activity(
                    "示例志愿活动乙",
                    "志愿公益",
                    "2001-03-04 05:06",
                    "2001-03-05 07:08",
                    Some(6.5),
                    Some(6.5),
                ),
            ],
        }
    }

    #[test]
    fn transcript_json_is_semantic_and_human_contains_table() {
        let data = VolunteerTranscriptData::from(&sample_transcript());
        let output = Output::new(&data, &data).expect("构造输出");

        assert_eq!(output.data()["summary"]["study_hours"], 10.5);
        assert_eq!(output.data()["summary"]["volunteer_hours"], 6.5);
        assert_eq!(output.data()["activities"][0]["name"], "示例活动甲");
        assert_eq!(output.data()["activities"][0]["category"], "思想成长");
        assert_eq!(output.data()["activities"][0]["study_hour"], 4.0);
        assert_eq!(
            output.data()["activities"][0]["volunteer_hours"],
            serde_json::Value::Null
        );
        assert!(output.data().get("headers").is_none());

        let text = output.human().human(&Theme::NoColor, 300);
        assert!(
            text.contains("第二课堂成绩单 · 志愿时 6.5 · 学时 10.5"),
            "{text}"
        );
        assert!(text.contains("活动"), "{text}");
        assert!(text.contains("类别"), "{text}");
        assert!(text.contains("时间"), "{text}");
        assert!(text.contains("志愿时"), "{text}");
        assert!(text.contains("示例活动甲"), "{text}");
        assert!(text.contains("思想成长"), "{text}");
        assert!(text.contains("2001-02-03 04:05~06:07"), "{text}");
        assert!(
            text.contains("2001-03-04 05:06 ~ 2001-03-05 07:08"),
            "{text}"
        );
        assert!(text.contains("示例志愿活动乙"), "{text}");
        assert!(text.contains("志愿公益"), "{text}");
    }

    #[test]
    fn empty_transcript_keeps_array_and_shows_hint() {
        let transcript = Transcript {
            summary: TranscriptSummary {
                study_hours: Some(0.0),
                volunteer_hours: Some(0.0),
            },
            activities: Vec::new(),
        };
        let data = VolunteerTranscriptData::from(&transcript);
        let output = Output::new(&data, &data).expect("构造输出");
        assert_eq!(output.data()["activities"], serde_json::json!([]));
        let text = output.human().human(&Theme::NoColor, 120);
        assert!(
            text.contains("第二课堂成绩单 · 志愿时 0 · 学时 0 · 暂无活动记录。"),
            "{text}"
        );
    }

    #[test]
    fn formats_time_ranges_and_missing_values() {
        assert_eq!(
            format_time_range(Some("2001-02-03 04:05"), Some("2001-02-03 06:07")),
            "2001-02-03 04:05~06:07"
        );
        assert_eq!(
            format_time_range(Some("2001-02-03 04:05"), Some("2001-02-04 06:07")),
            "2001-02-03 04:05 ~ 2001-02-04 06:07"
        );
        assert_eq!(format_time_range(None, None), "-");
        assert_eq!(format_time_range(Some("  "), None), "-");
        assert_eq!(
            format_time_range(Some("2001-02-03 04:05"), None),
            "2001-02-03 04:05"
        );
        assert_eq!(format_hours(Some(0.5)), "0.5");
        assert_eq!(format_hours(None), "-");
    }

    #[test]
    fn formats_missing_activity_fields() {
        let activity = TranscriptActivityData {
            name: String::new(),
            category: None,
            start_time: None,
            end_time: None,
            study_hour: None,
            volunteer_hours: None,
        };
        assert_eq!(activity_row(&activity), vec!["-", "-", "-", "-", "-"]);
    }
}
