//! HTTP 客户端: 手动重定向并收集 Cookie

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use reqwest::header::{
    CONTENT_TYPE, COOKIE, HeaderMap, HeaderName, HeaderValue, LOCATION, SET_COOKIE,
};
use reqwest::redirect::Policy;
use reqwest::{Method, StatusCode};
use serde::Serialize;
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
    dump: Option<Arc<ResponseDumper>>,
}

impl HttpClient {
    pub fn new() -> Result<Self, AppError> {
        Self::with_dump_dir(None)
    }

    /// 创建 HTTP 客户端；指定 `dump_dir` 时把每个响应原样落盘，便于采集夹具
    pub fn with_dump_dir(dump_dir: Option<&Path>) -> Result<Self, AppError> {
        let dump = match dump_dir {
            Some(dir) => {
                fs::create_dir_all(dir).map_err(|e| {
                    AppError::config(format!("创建响应落盘目录 {} 失败：{e}", dir.display()))
                })?;
                Some(Arc::new(ResponseDumper::new(dir.to_path_buf())))
            }
            None => None,
        };
        let inner = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(REQUEST_TIMEOUT)
            // 重定向手动驱动：每一跳都要收集 Set-Cookie，且状态检查需要禁止跟随
            .redirect(Policy::none())
            .build()
            .map_err(|e| AppError::network(format!("构建 HTTP 客户端失败: {e}")))?;
        Ok(Self { inner, dump })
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
            if let Some(dump) = &self.dump {
                dump.write(&method, &current, status, &response_headers, &body);
            }
            return Ok(HttpResponse {
                status,
                headers: response_headers,
                body: body.to_vec(),
                final_url: current,
            });
        }
    }
}

/// 响应落盘器：每个响应生成一对 `<序号>-<方法>-<路径>.raw` 与 `.json`
struct ResponseDumper {
    dir: PathBuf,
    counter: AtomicU64,
}

impl ResponseDumper {
    fn new(dir: PathBuf) -> Self {
        Self {
            dir,
            counter: AtomicU64::new(0),
        }
    }

    fn write(
        &self,
        method: &Method,
        url: &Url,
        status: StatusCode,
        headers: &HeaderMap,
        body: &[u8],
    ) {
        let sequence = self.counter.fetch_add(1, Ordering::SeqCst) + 1;
        let stem = format!(
            "{sequence:04}-{}-{}",
            method.as_str().to_ascii_lowercase(),
            path_slug(url.path())
        );
        let raw_name = format!("{stem}.raw");
        let raw_path = self.dir.join(&raw_name);
        let meta_path = self.dir.join(format!("{stem}.json"));

        let record = DumpRecord {
            sequence,
            method: method.as_str().to_owned(),
            url: safe_url(url),
            status: status.as_u16(),
            body_file: raw_name,
            content_type: header_value(headers, CONTENT_TYPE),
            location: headers
                .get(LOCATION)
                .and_then(|value| value.to_str().ok())
                .map(redact_location),
            headers: dump_headers(headers),
        };

        if let Err(error) = write_dump_files(&raw_path, &meta_path, body, &record) {
            tracing::warn!(
                dir = %self.dir.display(),
                error = %error,
                "写入响应落盘文件失败"
            );
        }
    }
}

#[derive(Debug, Serialize)]
struct DumpRecord {
    sequence: u64,
    method: String,
    url: String,
    status: u16,
    body_file: String,
    content_type: Option<String>,
    location: Option<String>,
    headers: Vec<DumpHeader>,
}

#[derive(Debug, Serialize)]
struct DumpHeader {
    name: String,
    value: String,
}

fn write_dump_files(
    raw_path: &Path,
    meta_path: &Path,
    body: &[u8],
    record: &DumpRecord,
) -> Result<(), String> {
    fs::write(raw_path, body).map_err(|e| format!("写入 {} 失败：{e}", raw_path.display()))?;
    let meta =
        serde_json::to_vec_pretty(record).map_err(|e| format!("序列化响应元数据失败：{e}"))?;
    fs::write(meta_path, meta).map_err(|e| format!("写入 {} 失败：{e}", meta_path.display()))
}

fn dump_headers(headers: &HeaderMap) -> Vec<DumpHeader> {
    headers
        .iter()
        .filter(|(name, _)| !is_sensitive_header(name.as_str()))
        .map(|(name, value)| {
            let name_text = name.as_str().to_ascii_lowercase();
            let value = value.to_str().unwrap_or("<非 UTF-8>");
            let value = if name_text == "location" {
                redact_location(value)
            } else {
                value.to_owned()
            };
            DumpHeader {
                name: name.as_str().to_owned(),
                value,
            }
        })
        .collect()
}

/// 不把凭据类响应头写入可直接分享的调试记录
fn is_sensitive_header(name: &str) -> bool {
    matches!(
        name.to_ascii_lowercase().as_str(),
        "set-cookie" | "cookie" | "authorization" | "proxy-authorization"
    )
}

fn header_value(headers: &HeaderMap, name: reqwest::header::HeaderName) -> Option<String> {
    headers
        .get(name)
        .and_then(|value| value.to_str().ok())
        .map(str::to_owned)
}

/// 去掉跳转地址中的查询参数，避免把 ticket/code 写入元数据
fn redact_location(location: &str) -> String {
    location
        .split(['?', '#'])
        .next()
        .unwrap_or(location)
        .to_owned()
}

fn path_slug(path: &str) -> String {
    let slug: String = path
        .trim_matches('/')
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || matches!(ch, '.' | '-' | '_') {
                ch.to_ascii_lowercase()
            } else {
                '_'
            }
        })
        .collect();
    let slug = slug.trim_matches('_');
    if slug.is_empty() {
        "root".to_owned()
    } else {
        slug.chars().take(80).collect()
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::app_paths;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    #[tokio::test]
    async fn dumps_response_body_and_sanitized_metadata() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/dump/check"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_raw(r#"{"ok":true}"#, "application/json")
                    .insert_header("Set-Cookie", "secret=value; Path=/")
                    .insert_header("X-Test", "ok"),
            )
            .mount(&server)
            .await;

        let dir = app_paths::test_subdir("http_dump_response");
        let client = HttpClient::with_dump_dir(Some(&dir)).expect("构建落盘客户端");
        let url = Url::parse(&format!("{}/dump/check?ticket=secret", server.uri()))
            .expect("解析 mock 地址");
        let mut jar = CookieJar::new();
        let response = client
            .get(&url, &mut jar, &[], false)
            .await
            .expect("请求成功");
        assert_eq!(response.body, br#"{"ok":true}"#);

        let mut entries: Vec<_> = fs::read_dir(&dir)
            .expect("读取落盘目录")
            .map(|entry| {
                entry
                    .expect("目录项")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        entries.sort();
        assert_eq!(
            entries,
            vec![
                "0001-get-dump_check.json".to_owned(),
                "0001-get-dump_check.raw".to_owned()
            ]
        );

        let raw = fs::read(dir.join("0001-get-dump_check.raw")).expect("读取原始响应");
        assert_eq!(raw, br#"{"ok":true}"#);
        let meta: serde_json::Value = serde_json::from_str(
            &fs::read_to_string(dir.join("0001-get-dump_check.json")).expect("读取元数据"),
        )
        .expect("解析元数据");
        assert_eq!(meta["sequence"], 1);
        assert_eq!(meta["method"], "GET");
        assert_eq!(meta["status"], 200);
        assert_eq!(meta["body_file"], "0001-get-dump_check.raw");
        assert_eq!(meta["content_type"], "application/json");
        assert!(
            meta["url"]
                .as_str()
                .is_some_and(|url| url.ends_with("/dump/check") && !url.contains("ticket"))
        );
        let headers = meta["headers"].to_string();
        assert!(headers.contains("x-test"), "headers: {headers}");
        assert!(!headers.contains("secret"), "headers: {headers}");
        assert!(!headers.contains("set-cookie"), "headers: {headers}");
    }
}
