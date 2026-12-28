//! register.hust.edu.cn 学期注册子系统 CAS 会话

use url::Url;

use crate::error::AppError;
use crate::state::cookies::CookieJar;
use crate::state::http::HttpClient;

pub const REGISTER_BASE_URL: &str = "https://register.hust.edu.cn";

/// 注册系统业务地址为 HTTPS，但 CAS 回调固定为 HTTP 的 `/caslogin`
pub const CAS_SERVICE_LOGIN_URL: &str =
    "https://pass.hust.edu.cn/cas/login?service=http%3A%2F%2Fregister.hust.edu.cn%2Fcaslogin";

pub const REGISTER_SESSION_COOKIE: &str = "JSESSIONID";

/// 检查 Cookie 中是否已有未过期的注册系统 `JSESSIONID`
pub fn has_session_cookie(jar: &CookieJar, base_url: &str) -> bool {
    let Ok(base) = Url::parse(base_url) else {
        return false;
    };
    let Some(host) = base.host_str() else {
        return false;
    };
    jar.find_unexpired(host, REGISTER_SESSION_COOKIE).is_some()
}

/// 使用已保存的 CAS 会话换取学期注册系统会话
pub async fn login(client: &HttpClient, jar: &mut CookieJar) -> Result<(), AppError> {
    login_at(client, jar, CAS_SERVICE_LOGIN_URL, REGISTER_BASE_URL).await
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
            !(cookie.name == REGISTER_SESSION_COOKIE
                && (cookie.domain == host
                    || (host.len() > cookie.domain.len()
                        && host.ends_with(&cookie.domain)
                        && host.as_bytes()[host.len() - cookie.domain.len() - 1] == b'.')))
        });
    }

    let response = client.get(&url, jar, &[], true).await?;
    if !response.status.is_success() && !response.status.is_redirection() {
        return Err(AppError::upstream(format!(
            "学期注册系统登录返回 HTTP {}",
            response.status.as_u16()
        )));
    }

    if !has_session_cookie(jar, base_url) {
        return Err(
            AppError::auth_required("学期注册系统登录失败，CAS 会话可能已失效")
                .with_hint("运行 hust auth login"),
        );
    }
    Ok(())
}
