//! lib.hust.edu.cn 图书馆借阅子系统 CAS 会话

use url::Url;

use crate::error::AppError;
use crate::state::cookies::CookieJar;
use crate::state::http::HttpClient;

pub const LIBRARY_BASE_URL: &str = "https://lib.hust.edu.cn";

/// 图书馆 CAS 登录入口，service 固定为图书馆 `/login`
pub const CAS_SERVICE_LOGIN_URL: &str =
    "https://pass.hust.edu.cn/cas/login?service=https%3a%2f%2flib.hust.edu.cn%2flogin";

pub const LIBRARY_SESSION_COOKIE: &str = "SmartLibraryUserSessionCookie";

const SESSION_COOKIE_NAMES: &[&str] = &[
    LIBRARY_SESSION_COOKIE,
    "SmartLibraryUserConstCookie",
    "sl.cas",
    ".AspNetCore.Session",
    "set",
];

/// 检查 Cookie 中是否已有未过期的图书馆会话
pub fn has_session_cookie(jar: &CookieJar, base_url: &str) -> bool {
    let Ok(base) = Url::parse(base_url) else {
        return false;
    };
    let Some(host) = base.host_str() else {
        return false;
    };
    jar.find_unexpired(host, LIBRARY_SESSION_COOKIE).is_some()
}

/// 使用已保存的 CAS 会话换取图书馆会话
pub async fn login(client: &HttpClient, jar: &mut CookieJar) -> Result<(), AppError> {
    login_at(client, jar, CAS_SERVICE_LOGIN_URL, LIBRARY_BASE_URL).await
}

pub async fn login_at(
    client: &HttpClient,
    jar: &mut CookieJar,
    cas_login_url: &str,
    base_url: &str,
) -> Result<(), AppError> {
    let url = Url::parse(cas_login_url)
        .map_err(|e| AppError::other(format!("无效的 CAS 子系统登录地址：{e}")))?;
    let host = Url::parse(base_url)
        .ok()
        .and_then(|url| url.host_str().map(str::to_ascii_lowercase));

    // 清除该站点旧会话，避免 CAS 已失效时仍被旧 Cookie 误判为登录成功
    if let Some(host) = host.as_deref() {
        jar.cookies.retain(|cookie| {
            let domain_matches = cookie.domain == host
                || (host.len() > cookie.domain.len()
                    && host.ends_with(&cookie.domain)
                    && host.as_bytes()[host.len() - cookie.domain.len() - 1] == b'.');
            !(domain_matches && SESSION_COOKIE_NAMES.contains(&cookie.name.as_str()))
        });
    }

    let response = client.get(&url, jar, &[], true).await?;
    if !response.status.is_success() && !response.status.is_redirection() {
        return Err(AppError::upstream(format!(
            "图书馆登录返回 HTTP {}",
            response.status.as_u16()
        )));
    }

    if !has_session_cookie(jar, base_url) {
        return Err(
            AppError::auth_required("图书馆登录失败，CAS 会话可能已失效")
                .with_hint("运行 hust auth login"),
        );
    }
    Ok(())
}
