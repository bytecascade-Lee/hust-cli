//! 时间格式化与 serde 适配

use jiff::Timestamp;
use jiff::civil::{Date, DateTime};
use serde::{Deserialize, Deserializer, Serializer};
use std::fmt;
use std::str::FromStr;

/// 规范 ISO 8601 时间字符串
///
/// - UTC
/// - 恒为三位小数
/// - 采用 `Z` 后缀
pub struct ISO8601<'a>(pub &'a Timestamp);

impl fmt::Display for ISO8601<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:.3}", self.0)
    }
}

/// 当前 UTC 时间戳
pub fn now() -> Timestamp {
    Timestamp::now()
}

/// 当前 UTC 时间的规范 ISO 8601 字符串
pub fn now_iso8601() -> String {
    ISO8601(&Timestamp::now()).to_string()
}

/// 当前本地日期
pub fn today() -> Date {
    jiff::ZonedDateTime::now().date()
}

/// 解析 `YYYY-MM-DD` 日期
pub fn parse_date(text: &str) -> Result<Date, jiff::Error> {
    Date::from_str(text.trim())
}

/// 解析 `YYYY-MM-DD HH:MM:SS`（也接受 `T` 分隔）的本地日期时间
pub fn parse_datetime(text: &str) -> Result<DateTime, jiff::Error> {
    let normalized = text.trim().replacen(' ', "T", 1);
    DateTime::from_str(&normalized)
}

/// 格式化为 `YYYY-MM-DD HH:MM:SS`
pub fn format_datetime(value: DateTime) -> String {
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        value.year(),
        value.month(),
        value.day(),
        value.hour(),
        value.minute(),
        value.second()
    )
}

/// `Date` <-> `YYYY-MM-DD`
pub mod civil_date {
    use super::*;

    pub fn serialize<S>(value: &Date, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.collect_str(value)
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<Date, D::Error>
    where
        D: Deserializer<'de>,
    {
        let text = String::deserialize(deserializer)?;
        parse_date(&text).map_err(serde::de::Error::custom)
    }
}

/// `Option<Date>` <-> `YYYY-MM-DD` 或 `null`
pub mod optional_civil_date {
    use super::*;

    pub fn serialize<S>(value: &Option<Date>, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match value {
            Some(date) => serializer.serialize_some(&date.to_string()),
            None => serializer.serialize_none(),
        }
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<Option<Date>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let text = Option::<String>::deserialize(deserializer)?;
        text.map(|text| parse_date(&text).map_err(serde::de::Error::custom))
            .transpose()
    }
}

/// `Timestamp` <-> 规范 ISO 8601
pub mod timestamp_iso8601 {
    use super::*;

    pub fn serialize<S>(value: &Timestamp, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.collect_str(&ISO8601(value))
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<Timestamp, D::Error>
    where
        D: Deserializer<'de>,
    {
        let text = String::deserialize(deserializer)?;
        Timestamp::from_str(&text).map_err(serde::de::Error::custom)
    }
}

/// `Option<Timestamp>` <-> 规范 ISO 8601 或 `null`
pub mod optional_timestamp_iso8601 {
    use super::*;
    use jiff::Timestamp;
    use serde::Serialize;

    struct ISOStr<'a>(&'a Timestamp);

    impl Serialize for ISOStr<'_> {
        fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
        where
            S: Serializer,
        {
            serializer.collect_str(&ISO8601(self.0))
        }
    }

    pub fn serialize<S>(value: &Option<Timestamp>, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        match value {
            Some(timestamp) => serializer.serialize_some(&ISOStr(timestamp)),
            None => serializer.serialize_none(),
        }
    }

    /// 非法时间按 `None` 处理
    pub fn deserialize<'de, D>(deserializer: D) -> Result<Option<Timestamp>, D::Error>
    where
        D: Deserializer<'de>,
    {
        let text = Option::<String>::deserialize(deserializer)?;
        Ok(text.and_then(|text| Timestamp::from_str(&text).ok()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Serialize;

    #[test]
    fn iso8601_is_fixed_width() {
        // 整秒：默认 Display 会输出 `…:00Z`，ISO8601 必须补足 `.000`
        let ts = Timestamp::from_str("2001-01-01T00:00:00Z").unwrap();
        assert_eq!(ISO8601(&ts).to_string(), "2001-01-01T00:00:00.000Z");

        let ts = Timestamp::from_str("2001-01-01T00:00:00.158Z").unwrap();
        assert_eq!(ISO8601(&ts).to_string(), "2001-01-01T00:00:00.158Z");
    }

    /// 非 UTC 输入会被归一化为 UTC —— 这正是定长串能直接比较的前提
    #[test]
    fn iso8601_normalizes_offset() {
        let ts = Timestamp::from_str("2001-01-01T08:00:00.158+08:00").unwrap();
        assert_eq!(ISO8601(&ts).to_string(), "2001-01-01T00:00:00.158Z");
    }

    #[test]
    fn iso8601_round_trips() {
        let ts = Timestamp::from_millisecond(1_700_000_000_123).unwrap();
        let text = ISO8601(&ts).to_string();
        assert_eq!(Timestamp::from_str(&text).unwrap(), ts);
    }

    /// 直接取当前时间的快捷方法必须产出可解析的定长 UTC 串
    #[test]
    fn now_iso8601_is_canonical() {
        let text = now_iso8601();
        assert_eq!(text.len(), 24, "应为定长 ISO 8601 串：{text:?}");
        assert_eq!(&text[19..20], ".", "小数位必须存在：{text}");
        assert!(text.ends_with('Z'), "必须是 UTC：{text}");
        Timestamp::from_str(&text).unwrap();
    }

    #[derive(Debug, Deserialize, PartialEq, Serialize)]
    struct Holder {
        #[serde(with = "timestamp_iso8601")]
        at: Timestamp,
    }

    #[test]
    fn timestamp_serde_round_trips() {
        let holder = Holder {
            at: Timestamp::from_str("2001-01-01T08:00:00.158+08:00").unwrap(),
        };
        let json = serde_json::to_string(&holder).unwrap();
        assert_eq!(json, r#"{"at":"2001-01-01T00:00:00.158Z"}"#);

        let parsed: Holder = serde_json::from_str(&json).unwrap();
        assert_eq!(parsed, holder);
    }

    #[test]
    fn timestamp_serde_rejects_invalid_input() {
        assert!(serde_json::from_str::<Holder>(r#"{"at":"not-a-time"}"#).is_err());
        assert!(serde_json::from_str::<Holder>(r#"{"at":1700000000}"#).is_err());
    }

    #[test]
    fn parses_civil_dates() {
        assert_eq!(parse_date("2001-05-30").unwrap().to_string(), "2001-05-30");
        assert!(parse_date("2001/05/30").is_err());
    }

    #[test]
    fn parses_civil_datetimes() {
        let parsed = parse_datetime("2001-12-20 00:00:00").expect("解析日期时间");
        assert_eq!(parsed.date().to_string(), "2001-12-20");
        assert_eq!(parsed.time().to_string(), "00:00:00");
        assert!(parse_datetime("not-a-time").is_err());
    }
}
