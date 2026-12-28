//! 全校电话查询（hkwxy.hust.edu.cn）

use serde::Deserialize;

use crate::error::AppError;
use crate::providers::hkwxy;
use crate::providers::site::SiteClient;

const PHONE_LIST_PATH: &str = "/tp_up/apps/preferredPhoneNumber/list";

/// 一条全校电话记录
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PhoneEntry {
    /// 单位名称
    pub unit_name: String,

    /// 电话号码
    pub telephone: String,
}

#[derive(Debug, Deserialize)]
struct RawPhoneEntry {
    #[serde(rename = "UNIT_NAME")]
    unit_name: String,

    #[serde(rename = "TELEPHONE")]
    telephone: String,
}

/// 按关键字查询全校电话；`keyword` 为空时返回全部记录
pub async fn fetch_phones(
    site: &mut SiteClient<'_>,
    keyword: &str,
) -> Result<Vec<PhoneEntry>, AppError> {
    let body = serde_json::json!({
        "keyword": keyword,
        "unitId": "",
    })
    .to_string();
    let raw: Vec<RawPhoneEntry> = hkwxy::post_portal_json(site, PHONE_LIST_PATH, &body).await?;

    Ok(raw
        .into_iter()
        .map(|entry| PhoneEntry {
            unit_name: entry.unit_name.trim().to_owned(),
            telephone: entry.telephone.trim().to_owned(),
        })
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_phone_entries_from_raw_fields() {
        let raw: Vec<RawPhoneEntry> = serde_json::from_str(
            r#"[{"TELEPHONE":"0000-0000","RESOURCE_ID":"id-1","UNIT_NAME":"示例单位","INDEX_KEY":"示"}]"#,
        )
        .expect("解析电话列表");
        let entries: Vec<PhoneEntry> = raw
            .into_iter()
            .map(|entry| PhoneEntry {
                unit_name: entry.unit_name.trim().to_owned(),
                telephone: entry.telephone.trim().to_owned(),
            })
            .collect();
        assert_eq!(
            entries,
            vec![PhoneEntry {
                unit_name: "示例单位".to_owned(),
                telephone: "0000-0000".to_owned(),
            }]
        );
    }
}
