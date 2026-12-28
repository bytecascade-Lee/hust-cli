//! petyxy.hust.edu.cn 学校体育平台 CAS 子系统会话
//!
//! 体育平台先通过 `/ggtypt/login` 生成子系统会话，再由 CAS 回调
//! `/ggtypt/dologin` 换取 `/pft` 路径下的 `JSESSIONID`。

use url::Url;

use crate::common::time::now;
use crate::error::AppError;
use crate::state::cookies::CookieJar;
use crate::state::http::HttpClient;

pub const PETYXY_BASE_URL: &str = "http://petyxy.hust.edu.cn";

/// CAS 入口：服务地址绑定体育平台登录回调
pub const CAS_SERVICE_LOGIN_URL: &str =
    "https://pass.hust.edu.cn/cas/login?service=http://petyxy.hust.edu.cn/ggtypt/dologin";

/// 体育平台会话 Cookie 名称
pub const PETYXY_SESSION_COOKIE: &str = "JSESSIONID";

/// 体育平台业务会话 Cookie 路径
const PETYXY_SESSION_PATH: &str = "/pft";

/// 体育平台子系统登录入口
const LOGIN_ENTRY_PATH: &str = "/ggtypt/login";

/// 业务落地页，作为 `service` 参数传给登录入口
const LOGIN_SERVICE_PATH: &str = "/pft/app/index";

/// 检查 Cookie 中是否已有未过期的 `/pft` 会话
pub fn has_session_cookie(jar: &CookieJar, base_url: &str) -> bool {
    let Ok(base) = Url::parse(base_url) else {
        return false;
    };
    let Some(host) = base.host_str() else {
        return false;
    };
    let now = now();
    jar.cookies.iter().any(|cookie| {
        let not_expired = cookie.expired_at.is_none_or(|expired_at| expired_at > now);
        cookie.name == PETYXY_SESSION_COOKIE
            && domain_matches(host, &cookie.domain)
            && (cookie.path == PETYXY_SESSION_PATH
                || cookie.path.starts_with(&format!("{PETYXY_SESSION_PATH}/")))
            && not_expired
    })
}

/// 使用已保存的 CAS 会话换取体育平台会话
pub async fn login(client: &HttpClient, jar: &mut CookieJar) -> Result<(), AppError> {
    login_at(client, jar, CAS_SERVICE_LOGIN_URL, PETYXY_BASE_URL).await
}

pub async fn login_at(
    client: &HttpClient,
    jar: &mut CookieJar,
    cas_login_url: &str,
    base_url: &str,
) -> Result<(), AppError> {
    let base =
        Url::parse(base_url).map_err(|e| AppError::other(format!("无效的体育平台地址：{e}")))?;
    let cas = Url::parse(cas_login_url)
        .map_err(|e| AppError::other(format!("无效的 CAS 子系统登录地址：{e}")))?;
    let host = base
        .host_str()
        .map(str::to_ascii_lowercase)
        .ok_or_else(|| AppError::other("体育平台地址缺少主机名"))?;

    clear_session_cookies(jar, &host);

    // 先访问登录入口保存 `/ggtypt` 会话，使后续 CAS 回调能回到 `/pft`
    let mut service = base
        .join(LOGIN_SERVICE_PATH)
        .map_err(|e| AppError::other(format!("无效的体育平台登录服务地址：{e}")))?;
    // 体育平台登录入口只接受 HTTP 的 service，HTTPS 会返回 `ERROR CODE 401`
    service
        .set_scheme("http")
        .map_err(|_| AppError::other("体育平台登录服务地址无法转换为 HTTP"))?;
    let mut entry = base
        .join(LOGIN_ENTRY_PATH)
        .map_err(|e| AppError::other(format!("无效的体育平台登录入口：{e}")))?;
    entry
        .query_pairs_mut()
        .append_pair("service", service.as_str());
    let entry_response = client.get(&entry, jar, &[], false).await?;
    if !entry_response.status.is_success() {
        return Err(AppError::upstream(format!(
            "体育平台登录入口返回 HTTP {}",
            entry_response.status.as_u16()
        )));
    }

    let response = client.get(&cas, jar, &[], true).await?;
    if !response.status.is_success() {
        return Err(AppError::upstream(format!(
            "体育平台子系统登录返回 HTTP {}",
            response.status.as_u16()
        )));
    }

    if !has_session_cookie(jar, base_url) {
        return Err(
            AppError::auth_required("体育平台子系统登录失败，CAS 会话可能已失效")
                .with_hint("运行 hust auth login"),
        );
    }
    Ok(())
}

fn clear_session_cookies(jar: &mut CookieJar, host: &str) {
    let now = now();
    jar.cookies.retain(|cookie| {
        let expired = cookie
            .expired_at
            .is_some_and(|expired_at| expired_at <= now);
        if expired {
            return false;
        }
        !(cookie.name == PETYXY_SESSION_COOKIE
            && domain_matches(host, &cookie.domain)
            && (cookie.path == PETYXY_SESSION_PATH
                || cookie.path == "/ggtypt"
                || cookie.path.starts_with(&format!("{PETYXY_SESSION_PATH}/"))
                || cookie.path.starts_with("/ggtypt/")))
    });
}

fn domain_matches(host: &str, domain: &str) -> bool {
    let domain = domain.trim_start_matches('.').to_ascii_lowercase();
    let host = host.to_ascii_lowercase();
    host == domain
        || (host.len() > domain.len()
            && host.ends_with(&domain)
            && host.as_bytes()[host.len() - domain.len() - 1] == b'.')
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::cookies::StoredCookie;

    #[test]
    fn session_cookie_requires_pft_path() {
        let base = "https://petyxy.hust.edu.cn";
        let mut jar = CookieJar::new();
        jar.insert_cookie(StoredCookie {
            domain: "petyxy.hust.edu.cn".to_owned(),
            path: "/ggtypt".to_owned(),
            name: PETYXY_SESSION_COOKIE.to_owned(),
            value: "subsystem".to_owned(),
            secure: false,
            http_only: true,
            expired_at: None,
        });
        assert!(!has_session_cookie(&jar, base));

        jar.insert_cookie(StoredCookie {
            domain: "petyxy.hust.edu.cn".to_owned(),
            path: "/pft".to_owned(),
            name: PETYXY_SESSION_COOKIE.to_owned(),
            value: "business".to_owned(),
            secure: false,
            http_only: true,
            expired_at: None,
        });
        assert!(has_session_cookie(&jar, base));
    }
}
