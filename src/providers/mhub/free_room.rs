//! mhub 空闲教室接口

use jiff::civil::Date;
use serde::{Deserialize, Deserializer};

use crate::error::AppError;
use crate::providers::site::{AuthFailurePolicy, SiteClient};

const BUILDING_LIST_PATH: &str = "/CommonController/jslOpthions";
const FREE_ROOM_PATH: &str = "/kxjsController/selectFreeRoom";

/// 可查询空闲教室的楼栋
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Building {
    #[serde(rename = "JXLBH")]
    pub code: String,

    #[serde(rename = "JXLMC")]
    pub name: String,

    #[serde(rename = "XQ", default)]
    pub campus_code: Option<String>,
}

impl Building {
    /// 校区代码对应的中文名称
    pub fn campus_name(&self) -> String {
        match self.campus_code.as_deref() {
            Some("1") => "主校区".to_owned(),
            Some("2") => "同济校区".to_owned(),
            Some("3") => "军山校区".to_owned(),
            Some(code) => format!("未知校区（{code}）"),
            None => "未知校区".to_owned(),
        }
    }
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Numberish {
    Number(u64),
    String(String),
    Null,
}

fn deserialize_optional_u32<'de, D>(deserializer: D) -> Result<Option<u32>, D::Error>
where
    D: Deserializer<'de>,
{
    match Numberish::deserialize(deserializer)? {
        Numberish::Number(value) => u32::try_from(value)
            .map(Some)
            .map_err(|_| serde::de::Error::custom(format!("数值超出范围：{value}"))),
        Numberish::String(text) => {
            let trimmed = text.trim();
            if trimmed.is_empty() {
                return Ok(None);
            }
            trimmed
                .parse::<u32>()
                .map(Some)
                .map_err(|_| serde::de::Error::custom(format!("无效的数字：{text}")))
        }
        Numberish::Null => Ok(None),
    }
}

/// 某个时段内的空闲教室
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct FreeRoom {
    #[serde(rename = "JSBH")]
    pub code: String,

    #[serde(rename = "JSMC")]
    pub name: String,

    #[serde(
        rename = "SZLC",
        default,
        deserialize_with = "deserialize_optional_u32"
    )]
    pub floor: Option<u32>,

    #[serde(
        rename = "JSRL",
        default,
        deserialize_with = "deserialize_optional_u32"
    )]
    pub capacity: Option<u32>,

    #[serde(rename = "JXLBH", default)]
    pub building_code: Option<String>,
}

#[derive(Debug, Deserialize)]
struct BuildingListResponse {
    #[serde(rename = "jslOpthions", default)]
    options: Option<Vec<Building>>,
}

#[derive(Debug, Deserialize)]
struct FreeRoomResponse {
    #[serde(rename = "dataList", default)]
    rooms: Option<Vec<FreeRoom>>,
}

/// 查询所有可查询楼栋
pub async fn fetch_buildings(site: &mut SiteClient<'_>) -> Result<Vec<Building>, AppError> {
    let response: BuildingListResponse = site.get_json(BUILDING_LIST_PATH, &[], &[]).await?;
    Ok(response.options.unwrap_or_default())
}

/// 查询指定日期、楼栋和节次范围内的空闲教室
pub async fn fetch_free_rooms(
    site: &mut SiteClient<'_>,
    date: Date,
    building: &str,
    start_period: u8,
    end_period: u8,
) -> Result<Vec<FreeRoom>, AppError> {
    if !(1..=11).contains(&start_period) {
        return Err(AppError::usage(format!(
            "起始节次必须在 1~11 之间：{start_period}"
        )));
    }
    if !(2..=12).contains(&end_period) {
        return Err(AppError::usage(format!(
            "结束节次必须在 2~12 之间：{end_period}"
        )));
    }
    if start_period >= end_period {
        return Err(AppError::usage(format!(
            "起始节次必须小于结束节次：{start_period}-{end_period}"
        )));
    }

    let date_text = date.to_string();
    let start_text = start_period.to_string();
    let end_text = end_period.to_string();
    let query = [
        ("sj", date_text.as_str()),
        ("jxlbh", building),
        ("qsjcp", start_text.as_str()),
        ("jsjcp", end_text.as_str()),
    ];
    let response: FreeRoomResponse = site
        .get_json_with_policy(
            FREE_ROOM_PATH,
            &query,
            &[("X-Requested-With", "XMLHttpRequest")],
            AuthFailurePolicy::MARKUP_OR_EMPTY,
        )
        .await?;
    Ok(response.rooms.unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_campus_codes() {
        let building = |code: Option<&str>| Building {
            code: "D091".to_owned(),
            name: "东九楼A".to_owned(),
            campus_code: code.map(str::to_owned),
        };
        assert_eq!(building(Some("1")).campus_name(), "主校区");
        assert_eq!(building(Some("2")).campus_name(), "同济校区");
        assert_eq!(building(Some("3")).campus_name(), "军山校区");
        assert_eq!(building(Some("9")).campus_name(), "未知校区（9）");
        assert_eq!(building(None).campus_name(), "未知校区");
    }
}
