//! hkwxy.hust.edu.cn 校园网套餐与流量使用情况

use std::fmt;
use std::str::FromStr;

use jiff::civil::Date;
use rust_decimal::Decimal;
use scraper::Html;
use serde::de::DeserializeOwned;

use crate::auth::hkwxy::{CAS_SERVICE_LOGIN_URL, HKWXY_BASE_URL};
use crate::common::amount::Amount;
use crate::common::time;
use crate::error::AppError;
use crate::providers::html;
use crate::providers::site::{AuthFailurePolicy, HtmlAuth, SiteAuth, SiteClient, SiteSpec};
use crate::state::cookies::CookieJar;
use crate::state::http::HttpClient;

const SERVICE_PLAN_PATH: &str = "/tp_up/apps/campusNetwork/servicePlan";
const PORTAL_PATH: &str = "/tp_up/v2?m=up";
const HTML_ACCEPT: &str = "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8";

/// 校园网登录页标记
const LOGIN_PAGE_MARKERS: &[&str] = &["pass.hust.edu.cn/cas/login", "统一身份认证系统"];

/// 创建校园网站点客户端
pub fn site<'a>(client: &'a HttpClient, jar: &'a mut CookieJar) -> SiteClient<'a> {
    site_with(client, jar, HKWXY_BASE_URL, CAS_SERVICE_LOGIN_URL)
}

/// 创建指定地址的校园网站点客户端，供测试与自定义入口使用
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
            "校园网",
            base_url,
            cas_login_url,
            SiteAuth::Hkwxy,
            AuthFailurePolicy {
                html: HtmlAuth::Contains(LOGIN_PAGE_MARKERS),
                empty: false,
            },
        ),
    )
}

/// 流量数值与单位
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Traffic {
    pub value: Decimal,
    pub unit: String,
}

impl fmt::Display for Traffic {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.value, self.unit)
    }
}

impl Traffic {
    pub fn parse(text: &str) -> Option<Self> {
        let text = text.trim();
        if text.is_empty() {
            return None;
        }
        let split = text
            .char_indices()
            .find(|(_, ch)| !(ch.is_ascii_digit() || *ch == '.'));
        let (number, unit) = match split {
            Some((index, _)) => (&text[..index], text[index..].trim()),
            None => (text, ""),
        };
        let value = Decimal::from_str(number).ok()?;
        if unit.is_empty() {
            return None;
        }
        Some(Self {
            value,
            unit: unit.to_owned(),
        })
    }
}

/// 一项流量使用情况
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetUsage {
    pub name: String,
    pub used: Option<Traffic>,
    pub remaining: Option<Traffic>,
    pub total: Option<Traffic>,
}

/// 校园网套餐与流量使用情况
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NetPlan {
    pub plan: Option<String>,
    pub balance: Option<Amount>,
    pub expires_on: Option<Date>,
    pub usages: Vec<NetUsage>,
}

/// 查询校园网套餐与流量使用情况
pub async fn fetch_plan(site: &mut SiteClient<'_>) -> Result<NetPlan, AppError> {
    let referer = site.referer(PORTAL_PATH);
    let html = site
        .get_text(
            SERVICE_PLAN_PATH,
            &[("item_id", "undefined")],
            &[("Accept", HTML_ACCEPT), ("Referer", referer.as_str())],
        )
        .await?;
    parse_plan(&html)
}

/// 向校园网门户 POST JSON 并反序列化响应
pub(crate) async fn post_portal_json<T: DeserializeOwned>(
    site: &mut SiteClient<'_>,
    path: &str,
    body: &str,
) -> Result<T, AppError> {
    let referer = site.referer(PORTAL_PATH);
    site.post_json(
        path,
        body,
        &[
            ("Content-Type", "application/json;charset=UTF-8"),
            ("Accept", "application/json, text/plain, */*"),
            ("X-Requested-With", "XMLHttpRequest"),
            ("Referer", referer.as_str()),
        ],
    )
    .await
}

fn strip_label(value: &str) -> &str {
    value
        .trim()
        .trim_start_matches(|ch: char| ch.is_whitespace() || ch == '：' || ch == ':')
        .trim()
}

fn parse_traffic_field(text: &str) -> Option<Traffic> {
    let text = text.trim();
    let text = text
        .strip_prefix("已用")
        .or_else(|| text.strip_prefix("剩余"))
        .or_else(|| text.strip_prefix("共"))
        .unwrap_or(text);
    Traffic::parse(strip_label(text))
}

fn parse_remaining_and_total(text: &str) -> (Option<Traffic>, Option<Traffic>) {
    let text = strip_label(text);
    let mut remaining = None;
    let mut total = None;
    for part in text.split('/') {
        let part = part.trim();
        if part.starts_with("剩余") {
            remaining = parse_traffic_field(part);
        } else if part.starts_with("共") {
            total = parse_traffic_field(part);
        } else if remaining.is_none() {
            remaining = parse_traffic_field(part);
        } else if total.is_none() {
            total = parse_traffic_field(part);
        }
    }
    (remaining, total)
}

/// 解析校园网套餐页面 HTML
pub fn parse_plan(html: &str) -> Result<NetPlan, AppError> {
    let document = Html::parse_document(html);
    let card_selector = html::selector("div.main-panel-card", "校园网页面")?;
    let header_selector = html::selector("div.panel-card-header", "校园网页面")?;
    let title_selector = html::selector("p.title-box", "校园网页面")?;

    let mut plan: Option<String> = None;
    let mut balance: Option<Amount> = None;
    let mut expires_on: Option<Date> = None;
    let mut usages: Vec<NetUsage> = Vec::new();
    let mut recognized = false;

    for card in document.select(&card_selector) {
        let headers: Vec<Vec<String>> = card
            .select(&header_selector)
            .map(|header| {
                header
                    .select(&title_selector)
                    .map(html::normalized_text)
                    .filter(|text| !text.is_empty())
                    .collect()
            })
            .filter(|texts: &Vec<String>| !texts.is_empty())
            .collect();

        let is_plan_panel = headers
            .iter()
            .any(|texts| texts.first().is_some_and(|text| text == "我的套餐"));
        let is_usage_panel = headers
            .iter()
            .any(|texts| texts.first().is_some_and(|text| text == "流量使用情况"));

        if is_plan_panel {
            recognized = true;
            for texts in headers {
                if texts.len() < 2 {
                    continue;
                }
                let label = texts[0].as_str();
                let value = texts[1].trim();
                match label {
                    "套餐" => plan = Some(value.to_owned()),
                    "余额" => {
                        balance = Some(parse_amount("余额", value)?);
                    }
                    "到期时间" => {
                        expires_on = Some(parse_date("到期时间", value)?);
                    }
                    _ => {}
                }
            }
        } else if is_usage_panel {
            recognized = true;
            let mut current: Option<NetUsage> = None;
            for texts in headers {
                match texts.as_slice() {
                    [only] if only == "流量使用情况" => {}
                    [only] => {
                        if only.starts_with("已用") {
                            if let Some(usage) = current.as_mut() {
                                usage.used = parse_traffic_field(only);
                            }
                        } else if only.starts_with("剩余") {
                            if let Some(usage) = current.as_mut() {
                                let (remaining, total) = parse_remaining_and_total(only);
                                usage.remaining = remaining;
                                usage.total = total;
                            }
                        } else {
                            if let Some(previous) = current.take() {
                                usages.push(previous);
                            }
                            current = Some(NetUsage {
                                name: only.clone(),
                                used: None,
                                remaining: None,
                                total: None,
                            });
                        }
                    }
                    [used_text, rest_text, ..] => {
                        if let Some(usage) = current.as_mut()
                            && used_text.starts_with("已用")
                        {
                            usage.used = parse_traffic_field(used_text);
                            let (remaining, total) = parse_remaining_and_total(rest_text);
                            usage.remaining = remaining;
                            usage.total = total;
                        }
                    }
                    [] => {}
                }
            }
            if let Some(previous) = current.take() {
                usages.push(previous);
            }
        }
    }

    if !recognized {
        return Err(AppError::upstream(
            "校园网套餐页面解析失败：未找到套餐或流量使用信息",
        ));
    }

    Ok(NetPlan {
        plan,
        balance,
        expires_on,
        usages,
    })
}

fn parse_amount(label: &str, value: &str) -> Result<Amount, AppError> {
    value
        .trim()
        .parse()
        .map_err(|e| AppError::upstream(format!("校园网页面{label}不是有效金额 `{value}`：{e}")))
}

fn parse_date(label: &str, value: &str) -> Result<Date, AppError> {
    time::parse_date(value)
        .map_err(|e| AppError::upstream(format!("校园网页面{label}不是有效日期 `{value}`：{e}")))
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE_HTML: &str = r##"<div id="servicePlanApp">
        <div class="main-panel-card">
            <div class="panel-card-header"><p class="title-box text-bold">我的套餐</p></div>
            <div class="panel-card-header"><p class="title-box">套餐</p><p class="title-box ">流量计费套餐</p></div>
            <div class="panel-card-header"><p class="title-box">余额</p><p class="title-box ">0.01</p></div>
            <div class="panel-card-header"><p class="title-box">到期时间</p><p class="title-box "> 2001-12-31 </p></div>
        </div>
        <div class="main-panel-card">
            <div class="panel-card-header"><p class="title-box text-bold">流量使用情况</p></div>
            <div class="panel-card-header"><p class="title-box">免费流量</p></div>
            <div class="panel-card-header"><p class="title-box">已用：17.56G</p><p class="title-box">剩余2.44G / 共20.00G</p></div>
            <div class="panel-card-header"><p class="title-box">计费流量</p></div>
            <div class="panel-card-header"><p class="title-box">已用：0.00G</p><p class="title-box">剩余40.00G / 共40.00G</p></div>
            <div class="panel-card-header"><p class="title-box">不限使用流量</p></div>
            <div class="panel-card-header"><p class="title-box">已用：0.00G</p></div>
        </div>
    </div>"##;

    #[test]
    fn parses_plan_balance_expiry_and_usages() {
        let plan = parse_plan(PAGE_HTML).expect("解析套餐");
        assert_eq!(plan.plan.as_deref(), Some("流量计费套餐"));
        assert_eq!(plan.balance.expect("余额").to_string(), "0.01");
        assert_eq!(plan.expires_on.expect("到期时间").to_string(), "2001-12-31");
        assert_eq!(plan.usages.len(), 3);

        let free = &plan.usages[0];
        assert_eq!(free.name, "免费流量");
        assert_eq!(
            free.used.as_ref().map(ToString::to_string),
            Some("17.56G".to_owned())
        );
        assert_eq!(
            free.remaining.as_ref().map(ToString::to_string),
            Some("2.44G".to_owned())
        );
        assert_eq!(
            free.total.as_ref().map(ToString::to_string),
            Some("20.00G".to_owned())
        );

        let unlimited = &plan.usages[2];
        assert_eq!(unlimited.name, "不限使用流量");
        assert_eq!(
            unlimited.used.as_ref().map(ToString::to_string),
            Some("0.00G".to_owned())
        );
        assert!(unlimited.remaining.is_none());
        assert!(unlimited.total.is_none());
    }

    #[test]
    fn rejects_page_without_known_panels() {
        let err = parse_plan("<html><body>other</body></html>").expect_err("应失败");
        assert_eq!(err.kind(), crate::error::ErrorKind::Upstream);
    }
}
