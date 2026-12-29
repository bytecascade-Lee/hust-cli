//! one.hust.edu.cn 业务接口

use serde::Deserialize;
use serde::de::DeserializeOwned;
use url::Url;

use crate::auth::one::{self as one_auth, CAS_OAUTH_LOGIN_URL, ONE_BASE_URL};
use crate::common::amount::Amount;
use crate::error::{AppError, ErrorKind};
use crate::providers::site::looks_like_markup;
use crate::state::cookies::CookieJar;
use crate::state::http::HttpClient;

const BALANCE_PATH: &str = "/apim/sems-tp-nup/card/balance/getHustPersonBalance";
const SCENE_PATH: &str = "/apim/sems-tp-nup/homePage/sceneData";

/// one.hust 站点配置
///
/// one 使用 OAuth2 accessToken 与场景 ID，不走 CAS 子系统会话，
/// 因此与 CAS 站点分开配置；token 刷新流程由 provider 自行编排。
#[derive(Debug, Clone)]
pub struct OneSite {
    base_url: String,
    cas_oauth_login_url: String,
}

impl OneSite {
    fn base_url(&self) -> &str {
        self.base_url.trim_end_matches('/')
    }
}

/// 创建默认 one 站点配置
pub fn site() -> OneSite {
    site_with(ONE_BASE_URL, CAS_OAUTH_LOGIN_URL)
}

/// 创建指定地址的 one 站点配置，供测试与自定义入口使用
pub fn site_with(base_url: impl Into<String>, cas_oauth_login_url: impl Into<String>) -> OneSite {
    OneSite {
        base_url: base_url.into(),
        cas_oauth_login_url: cas_oauth_login_url.into(),
    }
}

#[derive(Debug, Deserialize)]
struct BalanceResponse {
    code: i32,
    #[serde(default)]
    msg: String,
    data: Option<Balance>,
}

#[derive(Debug, Deserialize)]
struct SceneResponse {
    code: i32,
    #[serde(default)]
    msg: String,
    data: Option<SceneData>,
}

trait OneEnvelope {
    fn code(&self) -> i32;
    fn msg(&self) -> &str;
}

impl OneEnvelope for BalanceResponse {
    fn code(&self) -> i32 {
        self.code
    }

    fn msg(&self) -> &str {
        &self.msg
    }
}

impl OneEnvelope for SceneResponse {
    fn code(&self) -> i32 {
        self.code
    }

    fn msg(&self) -> &str {
        &self.msg
    }
}

#[derive(Debug, Deserialize)]
struct SceneData {
    #[serde(rename = "SCENE")]
    scene: Scene,
}

#[derive(Debug, Deserialize)]
struct Scene {
    #[serde(rename = "TEMPLATE", default)]
    templates: Vec<SceneTemplate>,
}

#[derive(Debug, Deserialize)]
struct SceneTemplate {
    #[serde(rename = "TEMPLATE_ID")]
    id: String,
}

/// 校园卡与网费余额
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Balance {
    #[serde(rename = "SCHOOL_CARD")]
    pub school_card: Amount,

    #[serde(rename = "INTERNET_FEES")]
    pub internet_fees: Amount,
}

/// 余额查询结果
#[derive(Debug, Clone)]
pub struct BalanceFetch {
    pub balance: Balance,
    /// 本次查询是否刷新过 accessToken
    pub refreshed_token: bool,
}

/// 查询余额；accessToken 缺失或失效时自动用 CAS 会话刷新并重试一次
pub async fn fetch_balance(
    client: &HttpClient,
    jar: &mut CookieJar,
) -> Result<BalanceFetch, AppError> {
    fetch_balance_with_site(client, jar, &site()).await
}

/// 使用指定 one 站点配置查询余额
pub async fn fetch_balance_with_site(
    client: &HttpClient,
    jar: &mut CookieJar,
    one_site: &OneSite,
) -> Result<BalanceFetch, AppError> {
    if let Some(token) = one_auth::access_token_cookie(jar, one_site.base_url()) {
        match fetch_balance_with_token(client, jar, one_site, &token).await {
            Ok(balance) => {
                return Ok(BalanceFetch {
                    balance,
                    refreshed_token: false,
                });
            }
            Err(err) if err.kind() == ErrorKind::AuthRequired => {}
            Err(err) => return Err(err),
        }
    }

    let token = one_auth::obtain_access_token_at(
        client,
        jar,
        &one_site.cas_oauth_login_url,
        &one_site.base_url,
    )
    .await?;
    let balance = fetch_balance_with_token(client, jar, one_site, &token).await?;
    Ok(BalanceFetch {
        balance,
        refreshed_token: true,
    })
}

async fn post_one<T: DeserializeOwned + OneEnvelope>(
    client: &HttpClient,
    jar: &mut CookieJar,
    base: &str,
    url: &Url,
    access_token: &str,
    extra_headers: &[(&str, &str)],
    context: &str,
) -> Result<T, AppError> {
    let referer = format!("{base}/");
    let authorization = format!("Bearer {access_token}");
    let mut headers: Vec<(&str, &str)> = vec![
        ("Accept", "application/json, text/javascript, */*; q=0.01"),
        ("Content-Type", "application/json;charset=UTF-8"),
        ("X-Requested-With", "XMLHttpRequest"),
        ("Referer", referer.as_str()),
        ("Authorization", authorization.as_str()),
    ];
    headers.extend_from_slice(extra_headers);
    let response = client.post(url, jar, &headers, "{}", false).await?;
    if matches!(response.status.as_u16(), 401 | 403) {
        return Err(AppError::auth_required("one.hust 登录已失效"));
    }
    if !response.status.is_success() {
        return Err(AppError::upstream(format!(
            "{context}返回 HTTP {}",
            response.status.as_u16()
        )));
    }
    if looks_like_markup(&response.body) {
        return Err(AppError::auth_required("one.hust 登录已失效"));
    }
    let parsed: T = serde_json::from_slice(&response.body)
        .map_err(|e| AppError::upstream(format!("{context}返回非 JSON 响应：{e}")))?;
    if matches!(parsed.code(), 401 | 403) {
        return Err(AppError::auth_required("one.hust 登录已失效"));
    }
    if parsed.code() != 200 {
        return Err(AppError::upstream(format!(
            "{context}失败：{}（code {}）",
            parsed.msg(),
            parsed.code()
        )));
    }
    Ok(parsed)
}

async fn fetch_scene_id(
    client: &HttpClient,
    jar: &mut CookieJar,
    base: &str,
    access_token: &str,
) -> Result<String, AppError> {
    let url = Url::parse(&format!("{base}{SCENE_PATH}"))
        .map_err(|e| AppError::other(format!("无效的场景信息地址：{e}")))?;
    let parsed: SceneResponse =
        post_one(client, jar, base, &url, access_token, &[], "获取场景信息").await?;
    parsed
        .data
        .and_then(|data| data.scene.templates.into_iter().next())
        .map(|template| template.id)
        .filter(|id| !id.is_empty())
        .ok_or_else(|| AppError::upstream("获取场景信息失败：响应缺少场景 ID"))
}

/// 使用指定 accessToken 查询余额
pub async fn fetch_balance_with_token(
    client: &HttpClient,
    jar: &mut CookieJar,
    one_site: &OneSite,
    access_token: &str,
) -> Result<Balance, AppError> {
    let base = one_site.base_url();
    let scene_id = fetch_scene_id(client, jar, base, access_token).await?;
    let url = Url::parse(&format!("{base}{BALANCE_PATH}"))
        .map_err(|e| AppError::other(format!("无效的余额查询地址：{e}")))?;
    let parsed: BalanceResponse = post_one(
        client,
        jar,
        base,
        &url,
        access_token,
        &[("sceneId", scene_id.as_str())],
        "查询余额",
    )
    .await?;
    parsed
        .data
        .ok_or_else(|| AppError::upstream("查询余额失败：响应缺少 data"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deserializes_balance_payload() {
        let payload = r#"{"code":200,"msg":"操作成功","data":{"SCHOOL_CARD":"88.50","INTERNET_FEES":"20.00"}}"#;
        let response: BalanceResponse = serde_json::from_str(payload).expect("反序列化余额");
        let balance = response.data.expect("存在 data");
        assert_eq!(balance.school_card.to_string(), "88.50");
        assert_eq!(balance.internet_fees.to_string(), "20.00");
    }
}
