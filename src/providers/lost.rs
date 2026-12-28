//! hkwxy.hust.edu.cn 失物招领查询

use jiff::civil::DateTime;
use serde::Deserialize;

use crate::common::time;
use crate::error::AppError;
use crate::providers::site::SiteClient;

const LOST_LIST_PATH: &str = "/tp_up/apps/lost/getInfopc";
const PORTAL_PATH: &str = "/tp_up/v2?m=up";
const JSON_CONTENT_TYPE: &str = "application/json;charset=UTF-8";
const JSON_ACCEPT: &str = "application/json, text/plain, */*";

/// 失物招领记录类型
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LostKind {
    /// 丢失启事
    Missing,
    /// 招领启事
    Found,
}

/// 失物招领记录状态
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LostStatus {
    /// 丢失：寻找中；招领：招领中
    Active,
    /// 丢失：已找到；招领：已领走
    Closed,
}

impl LostStatus {
    fn code(self) -> &'static str {
        match self {
            LostStatus::Active => "0",
            LostStatus::Closed => "1",
        }
    }
}

/// 查询范围
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LostScope {
    Missing(LostStatus),
    Found(LostStatus),
    /// 当前用户发布过的失物招领记录
    Mine,
}

/// 单条失物招领记录
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LostItem {
    /// 记录类型
    pub kind: LostKind,

    /// 记录状态
    pub status: LostStatus,

    /// 物品名称
    pub name: String,

    /// 地点
    pub location: Option<String>,

    /// 丢失或拾取时间
    pub time: Option<DateTime>,

    /// 联系方式
    pub contact: Option<String>,

    /// 备注
    pub remark: Option<String>,
}

/// 一页失物招领记录
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LostPage {
    pub page: u32,
    pub pages: u32,
    pub total: u32,
    pub items: Vec<LostItem>,
}

/// 查询失物招领记录
pub async fn fetch_page(
    site: &mut SiteClient<'_>,
    scope: LostScope,
    keyword: &str,
    page: u32,
    size: u32,
) -> Result<LostPage, AppError> {
    let body = build_body(scope, keyword, page, size).to_string();
    let referer = site.referer(PORTAL_PATH);
    let raw: RawLostPage = site
        .post_json(
            LOST_LIST_PATH,
            &body,
            &[
                ("Content-Type", JSON_CONTENT_TYPE),
                ("Accept", JSON_ACCEPT),
                ("X-Requested-With", "XMLHttpRequest"),
                ("Referer", referer.as_str()),
            ],
        )
        .await?;
    parse_page(raw)
}

fn build_body(scope: LostScope, keyword: &str, page: u32, size: u32) -> serde_json::Value {
    let mut body = serde_json::Map::new();
    body.insert("SEARCH_CONTENT".to_owned(), keyword.into());
    match scope {
        LostScope::Missing(status) => {
            body.insert("STATUS".to_owned(), status.code().into());
            body.insert("TYPE".to_owned(), "0".into());
        }
        LostScope::Found(status) => {
            body.insert("STATUS".to_owned(), status.code().into());
            body.insert("TYPE".to_owned(), "1".into());
        }
        LostScope::Mine => {}
    }
    body.insert("pageNum".to_owned(), page.into());
    body.insert("pageSize".to_owned(), size.into());
    serde_json::Value::Object(body)
}

#[derive(Debug, Deserialize)]
struct RawLostPage {
    #[serde(default, rename = "pageNum")]
    page_num: u32,

    #[serde(default)]
    total: u32,

    #[serde(default)]
    pages: u32,

    #[serde(default)]
    list: Vec<RawLostItem>,
}

#[derive(Debug, Deserialize)]
struct RawLostItem {
    #[serde(default, rename = "LOST_GOODS_NAME")]
    name: String,

    #[serde(default, rename = "LOST_LOCATION")]
    location: Option<String>,

    #[serde(default, rename = "LOST_TIME")]
    time: Option<String>,

    #[serde(default, rename = "CONTACT_INFORMATION")]
    contact: Option<String>,

    #[serde(default, rename = "LOST_GOODS_REMARK")]
    remark: Option<String>,

    #[serde(default, rename = "LOST_STATUS")]
    status: Option<String>,

    #[serde(default, rename = "LOST_INFO_TYPE")]
    info_type: Option<String>,
}

fn parse_page(raw: RawLostPage) -> Result<LostPage, AppError> {
    let items = raw
        .list
        .into_iter()
        .enumerate()
        .map(|(index, item)| parse_item(item, index))
        .collect::<Result<Vec<_>, _>>()?;
    Ok(LostPage {
        page: raw.page_num,
        pages: raw.pages,
        total: raw.total,
        items,
    })
}

fn parse_item(raw: RawLostItem, index: usize) -> Result<LostItem, AppError> {
    let kind = parse_kind(raw.info_type.as_deref(), index)?;
    let status = parse_status(raw.status.as_deref(), index)?;
    let time = parse_optional_time(raw.time.as_deref(), index)?;
    Ok(LostItem {
        kind,
        status,
        name: raw.name.trim().to_owned(),
        location: clean_optional(raw.location),
        time,
        contact: clean_optional(raw.contact),
        remark: clean_optional(raw.remark),
    })
}

fn parse_kind(value: Option<&str>, index: usize) -> Result<LostKind, AppError> {
    match value.map(str::trim) {
        Some("0") => Ok(LostKind::Missing),
        Some("1") => Ok(LostKind::Found),
        Some(other) => Err(AppError::upstream(format!(
            "失物招领记录 {index} 的类型 `{other}` 无效"
        ))),
        None => Err(AppError::upstream(format!(
            "失物招领记录 {index} 缺少 LOST_INFO_TYPE"
        ))),
    }
}

fn parse_status(value: Option<&str>, index: usize) -> Result<LostStatus, AppError> {
    match value.map(str::trim) {
        Some("0") => Ok(LostStatus::Active),
        Some("1") => Ok(LostStatus::Closed),
        Some(other) => Err(AppError::upstream(format!(
            "失物招领记录 {index} 的状态 `{other}` 无效"
        ))),
        None => Err(AppError::upstream(format!(
            "失物招领记录 {index} 缺少 LOST_STATUS"
        ))),
    }
}

fn parse_optional_time(value: Option<&str>, index: usize) -> Result<Option<DateTime>, AppError> {
    let Some(text) = value.map(str::trim).filter(|text| !text.is_empty()) else {
        return Ok(None);
    };
    let normalized = if text.len() == 16 {
        format!("{text}:00")
    } else {
        text.to_owned()
    };
    time::parse_datetime(&normalized)
        .map(Some)
        .map_err(|e| AppError::upstream(format!("失物招领记录 {index} 的时间 `{text}` 无效：{e}")))
}

fn clean_optional(value: Option<String>) -> Option<String> {
    value
        .map(|text| text.trim().to_owned())
        .filter(|text| !text.is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_body_for_scope() {
        let missing = build_body(LostScope::Missing(LostStatus::Active), "校园卡", 2, 20);
        assert_eq!(missing["SEARCH_CONTENT"], "校园卡");
        assert_eq!(missing["STATUS"], "0");
        assert_eq!(missing["TYPE"], "0");
        assert_eq!(missing["pageNum"], 2);
        assert_eq!(missing["pageSize"], 20);

        let found = build_body(LostScope::Found(LostStatus::Closed), "", 1, 12);
        assert_eq!(found["STATUS"], "1");
        assert_eq!(found["TYPE"], "1");

        let mine = build_body(LostScope::Mine, "", 1, 12);
        assert!(mine.get("STATUS").is_none());
        assert!(mine.get("TYPE").is_none());
    }

    #[test]
    fn parses_items_and_optional_time() {
        let raw: RawLostPage = serde_json::from_str(
            r#"{"pageNum":1,"total":1,"pages":1,"list":[{"LOST_GOODS_NAME":"示例物品","LOST_LOCATION":"示例地点","LOST_TIME":"2026-01-01 00:00","CONTACT_INFORMATION":"","LOST_GOODS_REMARK":"示例备注","LOST_STATUS":"0","LOST_INFO_TYPE":"0"}]}"#,
        )
        .expect("解析失物招领响应");
        let page = parse_page(raw).expect("解析失物招领结果");
        assert_eq!(page.total, 1);
        assert_eq!(page.items.len(), 1);
        assert_eq!(page.items[0].kind, LostKind::Missing);
        assert_eq!(page.items[0].status, LostStatus::Active);
        assert_eq!(page.items[0].name, "示例物品");
        assert_eq!(page.items[0].contact, None);
        assert_eq!(
            page.items[0].time.expect("时间").to_string(),
            "2026-01-01T00:00:00"
        );
    }

    #[test]
    fn rejects_unknown_status_and_type() {
        let item = RawLostItem {
            name: "示例物品".to_owned(),
            location: None,
            time: None,
            contact: None,
            remark: None,
            status: Some("2".to_owned()),
            info_type: Some("0".to_owned()),
        };
        let err = parse_item(item, 0).expect_err("未知状态应失败");
        assert_eq!(err.kind(), crate::error::ErrorKind::Upstream);

        let item = RawLostItem {
            name: "示例物品".to_owned(),
            location: None,
            time: None,
            contact: None,
            remark: None,
            status: Some("0".to_owned()),
            info_type: Some("9".to_owned()),
        };
        let err = parse_item(item, 0).expect_err("未知类型应失败");
        assert_eq!(err.kind(), crate::error::ErrorKind::Upstream);
    }
}
