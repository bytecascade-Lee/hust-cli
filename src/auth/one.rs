//! one.hust.edu.cn 认证与用户信息

use std::fmt;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use url::Url;

use crate::error::AppError;
use crate::state::cookies::{CookieJar, StoredCookie};
use crate::state::http::HttpClient;

pub const ONE_BASE_URL: &str = "https://one.hust.edu.cn";

/// CAS OAuth2 登录入口（`client_id=nup`，`redirect_uri=https://one.hust.edu.cn/cas.html`）
pub const CAS_OAUTH_LOGIN_URL: &str = "https://pass.hust.edu.cn/cas/login?service=https%3A%2F%2Fpass.hust.edu.cn%2Fcas%2Foauth2.0%2Fauthorize%3Fclient_id%3Dnup%26response_type%3Dcode%26redirect_uri%3Dhttps%253A%252F%252Fone.hust.edu.cn%252Fcas.html%253Fservice%253Dhttps%25253A%25252F%25252Fone.hust.edu.cn%25252F%26scope%3Dall";

const MAX_OAUTH_REDIRECTS: usize = 5;

/// one.hust 用户基本信息
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UserInfo {
    #[serde(rename = "USER_NAME", default)]
    pub name: Option<String>,

    #[serde(rename = "ID_NUMBER", default)]
    pub id_number: Option<String>,

    #[serde(rename = "ID_TYPE_NAME", default)]
    pub identity: Option<String>,

    #[serde(rename = "UNIT_NAME", default)]
    pub unit: Option<String>,

    #[serde(rename = "USER_SEX", default)]
    pub sex: Option<String>,

    #[serde(rename = "EMAIL", default)]
    pub email: Option<String>,

    #[serde(rename = "MOBILE", default)]
    pub mobile: Option<String>,
}

impl fmt::Display for UserInfo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let fields = [
            ("姓名", self.name.as_deref()),
            ("学号/工号", self.id_number.as_deref()),
            ("身份", self.identity.as_deref()),
            ("院系", self.unit.as_deref()),
            ("性别", self.sex.as_deref()),
            ("邮箱", self.email.as_deref()),
            ("手机", self.mobile.as_deref()),
        ];
        let lines: Vec<String> = fields
            .into_iter()
            .filter_map(|(label, value)| {
                value
                    .filter(|v| !v.is_empty())
                    .map(|v| format!("{label}：{v}"))
            })
            .collect();
        f.write_str(&lines.join("\n"))
    }
}

impl UserInfo {
    pub fn is_empty(&self) -> bool {
        self.to_string().is_empty()
    }
}

#[derive(Debug, Deserialize)]
struct TokenResponse {
    code: i32,
    #[serde(default)]
    msg: String,
    data: Option<TokenData>,
}

#[derive(Debug, Deserialize)]
struct TokenData {
    #[serde(rename = "accessToken", default)]
    access_token: Option<String>,
}

#[derive(Debug, Deserialize)]
struct MyInfoResponse {
    code: i32,
    #[serde(default)]
    msg: String,
    data: Option<UserInfo>,
}

trait OneResponse: DeserializeOwned {
    fn code(&self) -> i32;
    fn msg(&self) -> &str;
}

impl OneResponse for TokenResponse {
    fn code(&self) -> i32 {
        self.code
    }

    fn msg(&self) -> &str {
        &self.msg
    }
}

impl OneResponse for MyInfoResponse {
    fn code(&self) -> i32 {
        self.code
    }

    fn msg(&self) -> &str {
        &self.msg
    }
}

fn parse_one_response<T: OneResponse>(body: &[u8], context: &str) -> Result<T, AppError> {
    let parsed: T = serde_json::from_slice(body)
        .map_err(|e| AppError::upstream(format!("{context}返回非 JSON 响应：{e}")))?;
    if parsed.code() != 200 {
        return Err(AppError::upstream(format!(
            "{context}失败：{}（code {}）",
            parsed.msg(),
            parsed.code()
        )));
    }
    Ok(parsed)
}

/// 从 Cookie 中读取指定站点的未过期 one.hust accessToken
pub fn access_token_cookie(jar: &CookieJar, base_url: &str) -> Option<String> {
    jar.find_unexpired_for_url(base_url, "accessToken")
        .map(|cookie| cookie.value.clone())
}

/// 获取 one.hust accessToken 并读取 `getMyInfo`
pub async fn fetch_my_info(client: &HttpClient, jar: &mut CookieJar) -> Result<UserInfo, AppError> {
    let token = obtain_access_token(client, jar).await?;
    fetch_my_info_at(client, jar, ONE_BASE_URL, &token).await
}

/// 通过 CAS OAuth2 授权码换取 one.hust accessToken，并写入 Cookie
pub async fn obtain_access_token(
    client: &HttpClient,
    jar: &mut CookieJar,
) -> Result<String, AppError> {
    obtain_access_token_at(client, jar, CAS_OAUTH_LOGIN_URL, ONE_BASE_URL).await
}

pub async fn obtain_access_token_at(
    client: &HttpClient,
    jar: &mut CookieJar,
    cas_oauth_login_url: &str,
    one_base_url: &str,
) -> Result<String, AppError> {
    let mut current = Url::parse(cas_oauth_login_url)
        .map_err(|e| AppError::other(format!("无效的 CAS OAuth2 登录地址：{e}")))?;

    for _ in 0..MAX_OAUTH_REDIRECTS {
        let response = client.get(&current, jar, &[], false).await?;
        let Some(location) = response.location() else {
            return Err(AppError::upstream(format!(
                "CAS 未返回跳转地址（HTTP {}），会话可能已失效",
                response.status.as_u16()
            )));
        };
        let next = current
            .join(location)
            .map_err(|e| AppError::upstream(format!("无效的重定向地址 `{location}`：{e}")))?;

        let code = next
            .query_pairs()
            .find(|(key, _)| key == "code")
            .map(|(_, value)| value.into_owned())
            .filter(|value| !value.is_empty());

        if let Some(code) = code {
            let token = exchange_code(client, jar, one_base_url, &code).await?;
            store_access_token_cookie(jar, one_base_url, &token)?;
            return Ok(token);
        }
        current = next;
    }

    Err(AppError::upstream(format!(
        "CAS OAuth2 跳转超过 {MAX_OAUTH_REDIRECTS} 次，未获取到授权码"
    )))
}

async fn exchange_code(
    client: &HttpClient,
    jar: &mut CookieJar,
    one_base_url: &str,
    code: &str,
) -> Result<String, AppError> {
    let base = one_base_url.trim_end_matches('/');
    let token_url = Url::parse(&format!(
        "{base}/apim/sems-authc/oauth2/casToken/{code}/nup"
    ))
    .map_err(|e| AppError::other(format!("无效的 accessToken 地址：{e}")))?;
    let referer = format!("{base}/");
    let headers = [
        ("Accept", "application/json, text/javascript, */*; q=0.01"),
        ("X-Requested-With", "XMLHttpRequest"),
        ("Referer", referer.as_str()),
    ];
    let response = client.get(&token_url, jar, &headers, false).await?;
    if !response.status.is_success() {
        return Err(AppError::upstream(format!(
            "换取 accessToken 返回 HTTP {}",
            response.status.as_u16()
        )));
    }
    let parsed: TokenResponse = parse_one_response(&response.body, "换取 accessToken")?;
    parsed
        .data
        .and_then(|data| data.access_token)
        .filter(|token| !token.is_empty())
        .ok_or_else(|| AppError::upstream("换取 accessToken 失败：响应缺少 accessToken"))
}

fn store_access_token_cookie(
    jar: &mut CookieJar,
    one_base_url: &str,
    token: &str,
) -> Result<(), AppError> {
    let base = Url::parse(one_base_url)
        .map_err(|e| AppError::other(format!("无效的 one.hust 地址：{e}")))?;
    let Some(domain) = base.host_str() else {
        return Err(AppError::other("one.hust 地址缺少主机名"));
    };
    jar.insert_cookie(StoredCookie {
        domain: domain.to_ascii_lowercase(),
        path: "/".to_owned(),
        name: "accessToken".to_owned(),
        value: token.to_owned(),
        secure: base.scheme() == "https",
        http_only: false,
        expired_at: None,
    });
    Ok(())
}

/// 调用 `getMyInfo` 接口获取用户基本信息
pub async fn fetch_my_info_at(
    client: &HttpClient,
    jar: &mut CookieJar,
    one_base_url: &str,
    access_token: &str,
) -> Result<UserInfo, AppError> {
    let base = one_base_url.trim_end_matches('/');
    let url = Url::parse(&format!("{base}/apim/sems-tp-nup/infoData/getMyInfo"))
        .map_err(|e| AppError::other(format!("无效的用户信息地址：{e}")))?;
    let referer = format!("{base}/");
    let authorization = format!("Bearer {access_token}");
    let headers = [
        ("Accept", "application/json, text/javascript, */*; q=0.01"),
        ("Content-Type", "application/json;charset=UTF-8"),
        ("X-Requested-With", "XMLHttpRequest"),
        ("Referer", referer.as_str()),
        ("Authorization", authorization.as_str()),
    ];
    let response = client.post(&url, jar, &headers, "{}", false).await?;
    if !response.status.is_success() {
        return Err(AppError::upstream(format!(
            "获取用户信息返回 HTTP {}",
            response.status.as_u16()
        )));
    }
    let parsed: MyInfoResponse = parse_one_response(&response.body, "获取用户信息")?;
    let info = parsed
        .data
        .ok_or_else(|| AppError::upstream("获取用户信息失败：响应缺少 data"))?;
    if info.is_empty() {
        return Err(AppError::upstream("获取用户信息失败：返回字段为空"));
    }
    Ok(info)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn displays_basic_info_and_skips_missing_fields() {
        let info = UserInfo {
            name: Some("张三".to_owned()),
            id_number: Some("U000000001".to_owned()),
            identity: Some("本科生".to_owned()),
            unit: Some("示例学院".to_owned()),
            sex: None,
            email: None,
            mobile: None,
        };
        assert_eq!(
            info.to_string(),
            "姓名：张三\n学号/工号：U000000001\n身份：本科生\n院系：示例学院"
        );
        assert!(!info.is_empty());
    }

    #[test]
    fn empty_user_info_is_empty() {
        let info: UserInfo = serde_json::from_str("{}").expect("反序列化空对象");
        assert!(info.is_empty());
    }

    #[test]
    fn deserializes_api_payload() {
        let payload = r#"{
            "USER_NAME": "张三",
            "ID_NUMBER": "U000000001",
            "ID_TYPE_NAME": "本科生",
            "UNIT_NAME": "示例学院",
            "USER_SEX": "男",
            "EMAIL": null,
            "MOBILE": null,
            "EXTRA": "ignored"
        }"#;
        let info: UserInfo = serde_json::from_str(payload).expect("反序列化用户信息");
        assert_eq!(info.name.as_deref(), Some("张三"));
        assert_eq!(info.id_number.as_deref(), Some("U000000001"));
        assert_eq!(info.email, None);
    }
}
