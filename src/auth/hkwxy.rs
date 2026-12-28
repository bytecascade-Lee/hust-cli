//! hkwxy.hust.edu.cn 校园网 CAS 子系统会话

use url::Url;

use crate::error::AppError;
use crate::state::cookies::CookieJar;
use crate::state::http::HttpClient;

pub const HKWXY_BASE_URL: &str = "https://hkwxy.hust.edu.cn";

/// 通过 CAS 进入校园网门户，地址中的 `service` 必须与门户入口一致
pub const CAS_SERVICE_LOGIN_URL: &str = "https://pass.hust.edu.cn/cas/login?service=https%3A%2F%2Fhkwxy.hust.edu.cn%2Ftp_up%2Fv2%3Fm%3Dup";

/// 校园网门户会话 Cookie
pub const HKWXY_SESSION_COOKIE: &str = "JSESSIONID";

/// 检查 Cookie 中是否已有未过期的 hkwxy `JSESSIONID`
pub fn has_session_cookie(jar: &CookieJar, base_url: &str) -> bool {
    let Ok(base) = Url::parse(base_url) else {
        return false;
    };
    let Some(host) = base.host_str() else {
        return false;
    };
    jar.find_unexpired(host, HKWXY_SESSION_COOKIE).is_some()
}

/// 使用已保存的 CAS 会话换取校园网门户会话
pub async fn login(client: &HttpClient, jar: &mut CookieJar) -> Result<(), AppError> {
    login_at(client, jar, CAS_SERVICE_LOGIN_URL, HKWXY_BASE_URL).await
}

pub async fn login_at(
    client: &HttpClient,
    jar: &mut CookieJar,
    cas_service_login_url: &str,
    base_url: &str,
) -> Result<(), AppError> {
    let url = Url::parse(cas_service_login_url)
        .map_err(|e| AppError::other(format!("无效的 CAS 子系统登录地址：{e}")))?;
    let host = Url::parse(base_url)
        .ok()
        .and_then(|url| url.host_str().map(str::to_ascii_lowercase));

    // 清除该站点旧会话，避免 CAS 已失效时仍被旧 Cookie 误判为登录成功
    if let Some(host) = host.as_deref() {
        jar.cookies.retain(|cookie| {
            !(cookie.name == HKWXY_SESSION_COOKIE
                && (cookie.domain == host
                    || (host.len() > cookie.domain.len()
                        && host.ends_with(&cookie.domain)
                        && host.as_bytes()[host.len() - cookie.domain.len() - 1] == b'.')))
        });
    }

    let response = client.get(&url, jar, &[], true).await?;
    if !response.status.is_success() {
        return Err(AppError::upstream(format!(
            "校园网门户登录返回 HTTP {}",
            response.status.as_u16()
        )));
    }

    if !has_session_cookie(jar, base_url) {
        return Err(
            AppError::auth_required("校园网门户登录失败，CAS 会话可能已失效")
                .with_hint("运行 hust auth login"),
        );
    }
    Ok(())
}
