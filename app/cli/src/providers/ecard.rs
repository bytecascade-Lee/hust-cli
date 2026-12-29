//! ecard.m.hust.edu.cn 校园卡消费与充值账单

use jiff::civil::DateTime;
use rust_decimal::Decimal;
use serde::Deserialize;

use crate::auth::ecard::{self, CAS_LOGIN_URL, ECARD_BASE_URL};
use crate::common::amount::Amount;
use crate::common::time;
use crate::error::AppError;
use crate::providers::site::{AuthFailurePolicy, SiteAuth, SiteClient, SiteSpec};
use crate::state::cookies::CookieJar;
use crate::state::http::HttpClient;

const TURNOVER_PATH: &str = "/berserker-search/search/personal/turnover";
const PAGE_QUERY_SOURCE: &str = "h5";
const ORDER_BY: &str = "jndatetime";

/// 创建校园卡站点客户端
pub fn site<'a>(client: &'a HttpClient, jar: &'a mut CookieJar) -> SiteClient<'a> {
    site_with(client, jar, ECARD_BASE_URL, CAS_LOGIN_URL)
}

/// 创建指定地址的校园卡站点客户端，供测试与自定义入口使用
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
            "校园卡",
            base_url,
            cas_login_url,
            SiteAuth::Ecard,
            AuthFailurePolicy::HTML_NOT_AUTH,
        )
        .with_header_builder(ecard_headers),
    )
}

fn ecard_headers(spec: &SiteSpec, jar: &CookieJar) -> Vec<(String, String)> {
    let mut headers = vec![("synAccessSource".to_owned(), PAGE_QUERY_SOURCE.to_owned())];
    if let Some(token) = ecard::session_token(jar, &spec.base_url) {
        headers.push(("synjones-auth".to_owned(), format!("bearer {token}")));
    }
    headers
}

/// 单条校园卡账单
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bill {
    /// 交易时间（本地时间）
    pub time: DateTime,
    /// 交易类型（如消费、充值）
    pub turnover_type: String,
    /// 商户或交易摘要
    pub summary: String,
    /// 交易金额（元）
    pub amount: Amount,
    /// 交易后余额（元）
    pub balance: Option<Amount>,
    /// 支付方式
    pub pay_name: Option<String>,
    /// 消费方式（如小米手机NFC）
    pub consume_type: Option<String>,
    /// 消费地点
    pub location: Option<String>,
    /// 备注
    pub remark: Option<String>,
    /// 订单号
    pub order_id: Option<String>,
}

/// 一页校园卡账单
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BillPage {
    pub current: u32,
    pub size: u32,
    pub total: u32,
    pub pages: u32,
    pub records: Vec<Bill>,
}

/// 查询指定页账单
pub async fn fetch_page(
    site: &mut SiteClient<'_>,
    page: u32,
    size: u32,
) -> Result<BillPage, AppError> {
    let current_text = page.to_string();
    let size_text = size.to_string();
    let response: TurnoverResponse = site
        .get_json(
            TURNOVER_PATH,
            &[
                ("size", size_text.as_str()),
                ("current", current_text.as_str()),
                ("orderBy", ORDER_BY),
                ("synAccessSource", PAGE_QUERY_SOURCE),
            ],
            &[("Accept", "application/json")],
        )
        .await?;
    parse_page(response)
}

fn parse_page(response: TurnoverResponse) -> Result<BillPage, AppError> {
    if response.code != 200 {
        let message = response
            .msg
            .filter(|text| !text.trim().is_empty())
            .unwrap_or_else(|| "未知错误".to_owned());
        return Err(AppError::upstream(format!(
            "校园卡账单接口返回业务码 {}：{message}",
            response.code
        )));
    }
    let data = response
        .data
        .ok_or_else(|| AppError::upstream("校园卡账单接口缺少 data 字段"))?;
    let records = data
        .records
        .into_iter()
        .map(parse_record)
        .collect::<Result<Vec<_>, _>>()?;
    Ok(BillPage {
        current: data.current,
        size: data.size,
        total: data.total,
        pages: data.pages,
        records,
    })
}

fn parse_record(raw: RawRecord) -> Result<Bill, AppError> {
    let time_text = raw
        .jndatetime_str
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .ok_or_else(|| AppError::upstream("校园卡账单记录缺少交易时间"))?;
    let time = time::parse_datetime(time_text).map_err(|e| {
        AppError::upstream(format!("无法解析校园卡账单交易时间 `{time_text}`：{e}"))
    })?;

    let pay_name = normalize(raw.pay_name);
    let summary = normalize(raw.to_merchant)
        .or_else(|| normalize(raw.resume))
        .or_else(|| pay_name.clone())
        .unwrap_or_else(|| "未知".to_owned());

    Ok(Bill {
        time,
        turnover_type: normalize(raw.turnover_type).unwrap_or_else(|| "未知".to_owned()),
        summary,
        amount: Amount::new(Decimal::new(raw.tranamt, 2)),
        balance: raw
            .card_balance
            .map(|cents| Amount::new(Decimal::new(cents, 2))),
        pay_name,
        consume_type: normalize(raw.consume_type_name),
        location: normalize(raw.location_name),
        remark: normalize(raw.remark),
        order_id: normalize(raw.order_id),
    })
}

fn normalize(value: Option<String>) -> Option<String> {
    value
        .map(|text| text.trim().to_owned())
        .filter(|text| !text.is_empty())
}

#[derive(Debug, Deserialize)]
struct TurnoverResponse {
    code: i64,
    #[serde(default)]
    msg: Option<String>,
    #[serde(default)]
    data: Option<TurnoverData>,
}

#[derive(Debug, Deserialize)]
struct TurnoverData {
    #[serde(default)]
    records: Vec<RawRecord>,
    #[serde(default)]
    total: u32,
    #[serde(default)]
    size: u32,
    #[serde(default)]
    current: u32,
    #[serde(default)]
    pages: u32,
}

#[derive(Debug, Deserialize)]
struct RawRecord {
    #[serde(rename = "jndatetimeStr", default)]
    jndatetime_str: Option<String>,
    #[serde(rename = "turnoverType", default)]
    turnover_type: Option<String>,
    #[serde(rename = "toMerchant", default)]
    to_merchant: Option<String>,
    #[serde(default)]
    resume: Option<String>,
    #[serde(default)]
    tranamt: i64,
    #[serde(rename = "cardBalance", default)]
    card_balance: Option<i64>,
    #[serde(rename = "payName", default)]
    pay_name: Option<String>,
    #[serde(rename = "consumeTypeName", default)]
    consume_type_name: Option<String>,
    #[serde(rename = "locationName", default)]
    location_name: Option<String>,
    #[serde(default)]
    remark: Option<String>,
    #[serde(rename = "orderId", default)]
    order_id: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;

    #[test]
    fn parses_bill_page_and_amounts() {
        let response: TurnoverResponse = serde_json::from_str(
            r#"{
                "code": 200,
                "msg": "操作成功",
                "data": {
                    "records": [
                        {
                            "jndatetimeStr": "2001-12-26 00:00:00",
                            "turnoverType": "消费",
                            "toMerchant": "示例食堂",
                            "resume": "示例食堂-电子账户消费",
                            "tranamt": 1000,
                            "cardBalance": 2433,
                            "payName": "电子账户消费",
                            "consumeTypeName": "小米手机NFC",
                            "locationName": "9-233",
                            "remark": "",
                            "orderId": "ORDER-1"
                        },
                        {
                            "jndatetimeStr": "2001-12-26 00:00:00",
                            "turnoverType": "充值",
                            "toMerchant": "",
                            "resume": "电子账户银行转账",
                            "tranamt": 10000,
                            "cardBalance": 12433,
                            "payName": "电子账户银行转账",
                            "remark": ""
                        }
                    ],
                    "total": 2,
                    "size": 20,
                    "current": 1,
                    "pages": 1
                }
            }"#,
        )
        .expect("解析账单响应");

        let page = parse_page(response).expect("解析账单页");
        assert_eq!(page.total, 2);
        assert_eq!(page.records.len(), 2);
        let first = &page.records[0];
        assert_eq!(first.time.to_string(), "2001-12-26T00:00:00");
        assert_eq!(first.turnover_type, "消费");
        assert_eq!(first.summary, "示例食堂");
        assert_eq!(first.amount, Amount::from_str("10.00").expect("金额"));
        assert_eq!(
            first.balance,
            Some(Amount::from_str("24.33").expect("金额"))
        );
        assert_eq!(first.pay_name.as_deref(), Some("电子账户消费"));
        assert_eq!(first.consume_type.as_deref(), Some("小米手机NFC"));
        assert_eq!(first.location.as_deref(), Some("9-233"));
        assert_eq!(first.order_id.as_deref(), Some("ORDER-1"));

        let second = &page.records[1];
        assert_eq!(second.turnover_type, "充值");
        assert_eq!(second.summary, "电子账户银行转账");
        assert_eq!(second.amount, Amount::from_str("100.00").expect("金额"));
        assert_eq!(second.consume_type, None);
        assert_eq!(second.order_id, None);
    }

    #[test]
    fn rejects_non_success_business_code() {
        let response: TurnoverResponse =
            serde_json::from_str(r#"{"code":400,"msg":"查询失败","data":null}"#)
                .expect("解析错误响应");
        let error = parse_page(response).expect_err("应返回业务错误");
        assert!(error.message().contains("400"));
        assert!(error.message().contains("查询失败"));
    }

    #[test]
    fn uses_resume_when_merchant_is_empty() {
        let raw = RawRecord {
            jndatetime_str: Some("2001-12-26 00:00:00".to_owned()),
            turnover_type: Some("充值".to_owned()),
            to_merchant: Some(" ".to_owned()),
            resume: Some("电子账户银行转账".to_owned()),
            tranamt: 10000,
            card_balance: Some(12433),
            pay_name: None,
            consume_type_name: None,
            location_name: None,
            remark: None,
            order_id: None,
        };
        let bill = parse_record(raw).expect("解析记录");
        assert_eq!(bill.summary, "电子账户银行转账");
        assert_eq!(bill.pay_name, None);
    }
}
