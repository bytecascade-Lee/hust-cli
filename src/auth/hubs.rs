//! hubs.hust.edu.cn CAS 子系统会话

use url::Url;

use crate::error::AppError;
use crate::state::cookies::CookieJar;
use crate::state::http::HttpClient;

pub const HUBS_BASE_URL: &str = "https://hubs.hust.edu.cn";
pub const HUBS_SESSION_COOKIE: &str = "JSESSIONID";
pub const HUBS_XSRF_COOKIE: &str = "XSRF-TOKEN";

fn host_of(base_url: &str) -> Option<String> {
    Url::parse(base_url)
        .ok()?
        .host_str()
        .map(str::to_ascii_lowercase)
}

/// 检查 Cookie 中是否已有未过期的 hubs `JSESSIONID`
pub fn has_session_cookie(jar: &CookieJar, hubs_base_url: &str) -> bool {
    let Some(host) = host_of(hubs_base_url) else {
        return false;
    };
    jar.find_unexpired(&host, HUBS_SESSION_COOKIE).is_some()
}

/// 读取 hubs 的 `XSRF-TOKEN`
pub fn xsrf_token(jar: &CookieJar, hubs_base_url: &str) -> Option<String> {
    let host = host_of(hubs_base_url)?;
    jar.find_unexpired(&host, HUBS_XSRF_COOKIE)
        .map(|cookie| cookie.value.clone())
}

/// 使用已保存的 CAS 会话建立 hubs 子系统会话
pub async fn login(client: &HttpClient, jar: &mut CookieJar) -> Result<(), AppError> {
    login_at(client, jar, HUBS_BASE_URL).await
}

pub async fn login_at(
    client: &HttpClient,
    jar: &mut CookieJar,
    hubs_base_url: &str,
) -> Result<(), AppError> {
    let base = hubs_base_url.trim_end_matches('/');
    let url = Url::parse(&format!("{base}/cas/login"))
        .map_err(|e| AppError::other(format!("无效的 hubs CAS 登录地址：{e}")))?;
    client.get(&url, jar, &[], true).await?;

    if !has_session_cookie(jar, hubs_base_url) {
        return Err(
            AppError::auth_required("hubs 子系统登录失败，CAS 会话可能已失效")
                .with_hint("运行 hust auth login"),
        );
    }
    Ok(())
}
