//! hubs.hust.edu.cn 业务接口公共层

pub mod schedule;

use serde::de::DeserializeOwned;
use url::Url;

use crate::auth::hubs as hubs_auth;
use crate::error::{AppError, ErrorKind};
use crate::state::cookies::CookieJar;
use crate::state::http::{HttpClient, HttpResponse};

const HUBS_REFERER_PATH: &str = "/basicInformation/scheduleInformation/index";

/// 发送需要 hubs 会话的 GET 请求并反序列化 JSON
pub(crate) async fn get_json<T: DeserializeOwned>(
    client: &HttpClient,
    jar: &mut CookieJar,
    base_url: &str,
    path: &str,
    query: &[(&str, &str)],
) -> Result<T, AppError> {
    let bytes = get_bytes(client, jar, base_url, path, query).await?;
    serde_json::from_slice(&bytes)
        .map_err(|e| AppError::upstream(format!("hubs 接口 {path} 返回非 JSON 响应：{e}")))
}

async fn get_bytes(
    client: &HttpClient,
    jar: &mut CookieJar,
    base_url: &str,
    path: &str,
    query: &[(&str, &str)],
) -> Result<Vec<u8>, AppError> {
    if !hubs_auth::has_session_cookie(jar, base_url) {
        hubs_auth::login_at(client, jar, base_url).await?;
    }

    match fetch_once(client, jar, base_url, path, query).await {
        Ok(bytes) => Ok(bytes),
        Err(err) if err.kind() == ErrorKind::AuthRequired => {
            hubs_auth::login_at(client, jar, base_url).await?;
            fetch_once(client, jar, base_url, path, query).await
        }
        Err(err) => Err(err),
    }
}

async fn fetch_once(
    client: &HttpClient,
    jar: &mut CookieJar,
    base_url: &str,
    path: &str,
    query: &[(&str, &str)],
) -> Result<Vec<u8>, AppError> {
    let response = send_once(client, jar, base_url, path, query).await?;
    if is_auth_failure(&response) {
        return Err(AppError::auth_required("hubs 登录已失效"));
    }
    if !response.status.is_success() {
        return Err(AppError::upstream(format!(
            "hubs 接口 {path} 返回 HTTP {}",
            response.status.as_u16()
        )));
    }
    Ok(response.body)
}

async fn send_once(
    client: &HttpClient,
    jar: &mut CookieJar,
    base_url: &str,
    path: &str,
    query: &[(&str, &str)],
) -> Result<HttpResponse, AppError> {
    let base = base_url.trim_end_matches('/');
    let mut url = Url::parse(&format!("{base}{path}"))
        .map_err(|e| AppError::other(format!("无效的 hubs 请求地址：{e}")))?;
    if !query.is_empty() {
        url.query_pairs_mut().extend_pairs(query);
    }
    let referer = format!("{base}{HUBS_REFERER_PATH}");
    let mut headers = vec![
        ("Accept", "application/json, text/plain, */*"),
        ("Referer", referer.as_str()),
    ];
    let xsrf = hubs_auth::xsrf_token(jar, base_url);
    if let Some(token) = xsrf.as_deref() {
        headers.push(("x-xsrf-token", token));
    }

    client.get(&url, jar, &headers, false).await
}

fn is_auth_failure(response: &HttpResponse) -> bool {
    matches!(response.status.as_u16(), 401 | 403)
        || response.status.is_redirection()
        || looks_like_html(&response.body)
}

fn looks_like_html(body: &[u8]) -> bool {
    body.iter()
        .find(|byte| !byte.is_ascii_whitespace())
        .is_some_and(|byte| *byte == b'<')
}
