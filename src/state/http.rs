//! HTTP 客户端: 手动重定向并收集 Cookie

use std::time::{Duration, Instant};

use reqwest::header::{COOKIE, HeaderMap, HeaderName, HeaderValue, LOCATION, SET_COOKIE};
use reqwest::redirect::Policy;
use reqwest::{Method, StatusCode};
use url::Url;

use crate::error::AppError;
use crate::state::cookies::CookieJar;

pub const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/135.0.0.0 Safari/537.36";

const MAX_REDIRECTS: usize = 10;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Debug, Clone)]
pub struct HttpResponse {
    pub status: StatusCode,
    pub headers: HeaderMap,
    pub body: Vec<u8>,
    pub final_url: Url,
}

impl HttpResponse {
    pub fn location(&self) -> Option<&str> {
        self.headers.get(LOCATION).and_then(|v| v.to_str().ok())
    }
}

pub struct HttpClient {
    inner: reqwest::Client,
}

impl HttpClient {
    pub fn new() -> Result<Self, AppError> {
        let inner = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(REQUEST_TIMEOUT)
            // 重定向手动驱动：每一跳都要收集 Set-Cookie，且状态检查需要禁止跟随
            .redirect(Policy::none())
            .build()
            .map_err(|e| AppError::network(format!("构建 HTTP 客户端失败: {e}")))?;
        Ok(Self { inner })
    }

    pub async fn get(
        &self,
        url: &Url,
        jar: &mut CookieJar,
        headers: &[(&str, &str)],
        follow_redirects: bool,
    ) -> Result<HttpResponse, AppError> {
        self.send(Method::GET, url, jar, headers, None, follow_redirects)
            .await
    }

    pub async fn post(
        &self,
        url: &Url,
        jar: &mut CookieJar,
        headers: &[(&str, &str)],
        body: &str,
        follow_redirects: bool,
    ) -> Result<HttpResponse, AppError> {
        self.send(
            Method::POST,
            url,
            jar,
            headers,
            Some(body),
            follow_redirects,
        )
        .await
    }

    async fn send(
        &self,
        method: Method,
        url: &Url,
        jar: &mut CookieJar,
        headers: &[(&str, &str)],
        body: Option<&str>,
        follow_redirects: bool,
    ) -> Result<HttpResponse, AppError> {
        let extra_headers = parse_headers(headers)?;
        let mut current = url.clone();
        let mut hops = 0usize;

        loop {
            let mut request = self.inner.request(method.clone(), current.clone());
            if let Some(cookie_header) = jar.header_for(&current) {
                request = request.header(COOKIE, cookie_header);
            }
            for (name, value) in &extra_headers {
                request = request.header(name, value);
            }
            if let Some(body) = body {
                request = request.body(body.to_owned());
            }

            let started = Instant::now();
            let logged_url = safe_url(&current);
            let response = request.send().await.map_err(|e| {
                tracing::warn!(
                    method = %method,
                    url = %logged_url,
                    error = %e,
                    "HTTP 请求失败"
                );
                AppError::network(format!("请求 {method} {current} 失败：{e}"))
            })?;
            let status = response.status();
            let elapsed_ms = started.elapsed().as_millis() as u64;
            tracing::debug!(
                method = %method,
                url = %logged_url,
                status = status.as_u16(),
                elapsed_ms,
                "HTTP 响应"
            );
            if status.is_client_error() || status.is_server_error() {
                tracing::warn!(
                    method = %method,
                    url = %logged_url,
                    status = status.as_u16(),
                    elapsed_ms,
                    "HTTP 响应状态异常"
                );
            }
            let response_headers = response.headers().clone();

            for value in response_headers.get_all(SET_COOKIE) {
                if let Ok(raw) = value.to_str() {
                    jar.ingest_set_cookie(&current, raw);
                }
            }

            if follow_redirects
                && status.is_redirection()
                && let Some(location) = response_headers.get(LOCATION).and_then(|v| v.to_str().ok())
            {
                if hops >= MAX_REDIRECTS {
                    return Err(AppError::upstream(format!("跟随 {url} 的重定向次数过多")));
                }
                let next = current.join(location).map_err(|e| {
                    AppError::upstream(format!("无效的重定向地址 `{location}`：{e}"))
                })?;
                hops += 1;
                current = next;
                continue;
            }

            let body = response
                .bytes()
                .await
                .map_err(|e| AppError::network(format!("读取 {current} 响应失败：{e}")))?;
            return Ok(HttpResponse {
                status,
                headers: response_headers,
                body: body.to_vec(),
                final_url: current,
            });
        }
    }
}

/// 仅保留协议、主机和路径，避免把查询参数中的票据写入日志
fn safe_url(url: &Url) -> String {
    format!("{}{}", url.origin().ascii_serialization(), url.path())
}

fn parse_headers(headers: &[(&str, &str)]) -> Result<Vec<(HeaderName, HeaderValue)>, AppError> {
    headers
        .iter()
        .map(|(name, value)| {
            let name = HeaderName::from_bytes(name.as_bytes())
                .map_err(|e| AppError::other(format!("无效的请求头名称 `{name}`：{e}")))?;
            let value = HeaderValue::from_str(value)
                .map_err(|e| AppError::other(format!("无效的请求头值：{e}")))?;
            Ok((name, value))
        })
        .collect()
}
