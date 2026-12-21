//! mhub.hust.edu.cn 业务接口公共层

pub mod exam;
pub mod grade;

use reqwest::Method;
use serde::de::DeserializeOwned;
use url::Url;

use crate::auth::mhub;
use crate::error::{AppError, ErrorKind};
use crate::state::cookies::CookieJar;
use crate::state::http::{HttpClient, HttpResponse};

const MHUB_REFERER_PATH: &str = "/ksapController/urlUserKs";

struct RequestSpec<'a> {
    method: Method,
    path: &'a str,
    body: Option<&'a str>,
    html_is_auth: bool,
}

/// 发送需要 mhub 会话的请求并反序列化 JSON
pub(crate) async fn request_json<T: DeserializeOwned>(
    client: &HttpClient,
    jar: &mut CookieJar,
    base_url: &str,
    cas_login_url: &str,
    method: Method,
    path: &str,
    body: Option<&str>,
) -> Result<T, AppError> {
    let spec = RequestSpec {
        method,
        path,
        body,
        html_is_auth: true,
    };
    let text = request_text_inner(client, jar, base_url, cas_login_url, spec).await?;
    serde_json::from_str(&text)
        .map_err(|e| AppError::upstream(format!("mhub 接口 {path} 返回非 JSON 响应：{e}")))
}

/// 发送需要 mhub 会话的请求并读取 UTF-8 文本
pub(crate) async fn request_text(
    client: &HttpClient,
    jar: &mut CookieJar,
    base_url: &str,
    cas_login_url: &str,
    method: Method,
    path: &str,
    body: Option<&str>,
) -> Result<String, AppError> {
    let spec = RequestSpec {
        method,
        path,
        body,
        html_is_auth: false,
    };
    request_text_inner(client, jar, base_url, cas_login_url, spec).await
}

async fn request_text_inner(
    client: &HttpClient,
    jar: &mut CookieJar,
    base_url: &str,
    cas_login_url: &str,
    spec: RequestSpec<'_>,
) -> Result<String, AppError> {
    let path = spec.path;
    let bytes = request_bytes(client, jar, base_url, cas_login_url, &spec).await?;
    String::from_utf8(bytes)
        .map_err(|e| AppError::upstream(format!("mhub 接口 {path} 返回非 UTF-8 文本：{e}")))
}

async fn request_bytes(
    client: &HttpClient,
    jar: &mut CookieJar,
    base_url: &str,
    cas_login_url: &str,
    spec: &RequestSpec<'_>,
) -> Result<Vec<u8>, AppError> {
    if !mhub::has_session_cookie(jar, base_url) {
        mhub::login_at(client, jar, cas_login_url, base_url).await?;
    }

    match fetch_once(client, jar, base_url, spec).await {
        Ok(bytes) => Ok(bytes),
        Err(err) if err.kind() == ErrorKind::AuthRequired => {
            mhub::login_at(client, jar, cas_login_url, base_url).await?;
            fetch_once(client, jar, base_url, spec).await
        }
        Err(err) => Err(err),
    }
}

async fn fetch_once(
    client: &HttpClient,
    jar: &mut CookieJar,
    base_url: &str,
    spec: &RequestSpec<'_>,
) -> Result<Vec<u8>, AppError> {
    let response = send_once(client, jar, base_url, spec).await?;
    if is_auth_failure(&response, spec.html_is_auth) {
        return Err(AppError::auth_required("mhub 登录已失效"));
    }
    if !response.status.is_success() {
        return Err(AppError::upstream(format!(
            "mhub 接口 {} 返回 HTTP {}",
            spec.path,
            response.status.as_u16()
        )));
    }
    Ok(response.body)
}

async fn send_once(
    client: &HttpClient,
    jar: &mut CookieJar,
    base_url: &str,
    spec: &RequestSpec<'_>,
) -> Result<HttpResponse, AppError> {
    let base = base_url.trim_end_matches('/');
    let url = Url::parse(&format!("{base}{}", spec.path))
        .map_err(|e| AppError::other(format!("无效的 mhub 请求地址：{e}")))?;
    let referer = format!("{base}{MHUB_REFERER_PATH}");
    let mut headers = vec![
        ("Accept", "application/json, text/plain, */*"),
        ("Referer", referer.as_str()),
    ];
    let content_type = "application/json;charset=UTF-8";
    if spec.method == Method::POST {
        headers.push(("Content-Type", content_type));
    }

    if spec.method == Method::POST {
        client
            .post(&url, jar, &headers, spec.body.unwrap_or(""), false)
            .await
    } else {
        client.get(&url, jar, &headers, false).await
    }
}

fn is_auth_failure(response: &HttpResponse, html_is_auth: bool) -> bool {
    matches!(response.status.as_u16(), 401 | 403)
        || response.status.is_redirection()
        || (html_is_auth && looks_like_html(&response.body))
}

fn looks_like_html(body: &[u8]) -> bool {
    body.iter()
        .find(|byte| !byte.is_ascii_whitespace())
        .is_some_and(|byte| *byte == b'<')
}
