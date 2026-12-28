//! ecard.m.hust.edu.cn 校园卡系统会话
//!
//! 校园卡系统不直接接受 CAS Cookie：先进入 `neusoftCas` 子系统入口，
//! 经 CAS 票据回调后从重定向地址中的 `synjones-auth` 取得 bearer 令牌。
//! 令牌不属于服务端下发的普通 Cookie，这里以私有 Cookie 形式存入同一
//! `CookieJar`，并由站点客户端读取后写入请求头。

use url::Url;

use crate::common::time::now;
use crate::error::AppError;
use crate::state::cookies::{CookieJar, StoredCookie};
use crate::state::http::HttpClient;

pub const ECARD_BASE_URL: &str = "http://ecard.m.hust.edu.cn:81";

/// 校园卡系统 CAS 子系统入口；`targetUrl` 必须与门户入口保持一致
pub const CAS_LOGIN_URL: &str = "http://ecard.m.hust.edu.cn:81/berserker-auth/cas/login/neusoftCas?targetUrl=http%3A%2F%2Fecard.m.hust.edu.cn%3A81%2Fberserker-base%2Fredirect%3FappId%3D12%26type%3Dapp%26loginFrom%3Dh5%26synAccessSource%3Dh5";

/// 保存 `synjones-auth` 令牌的私有 Cookie 名称
pub const TOKEN_COOKIE: &str = "__hust_cli_ecard_token";

/// 私有 Cookie 路径：避免随普通请求作为 Cookie 发送
const TOKEN_COOKIE_PATH: &str = "/__hust_cli";

const TOKEN_QUERY_KEY: &str = "synjones-auth";
const ECARD_SESSION_COOKIES: [&str; 3] = ["SESSION", "TGC", TOKEN_COOKIE];
const MAX_REDIRECTS: usize = 12;

/// 读取当前有效的校园卡 bearer 令牌
pub fn session_token(jar: &CookieJar, base_url: &str) -> Option<String> {
    let host = Url::parse(base_url).ok()?.host_str()?.to_ascii_lowercase();
    jar.find_unexpired(&host, TOKEN_COOKIE)
        .map(|cookie| cookie.value.clone())
}

/// 检查 Cookie 中是否已有未过期的校园卡令牌
pub fn has_session_cookie(jar: &CookieJar, base_url: &str) -> bool {
    session_token(jar, base_url).is_some()
}

/// 使用已保存的 CAS 会话换取校园卡 bearer 令牌
pub async fn login(client: &HttpClient, jar: &mut CookieJar) -> Result<(), AppError> {
    login_at(client, jar, CAS_LOGIN_URL, ECARD_BASE_URL).await
}

pub async fn login_at(
    client: &HttpClient,
    jar: &mut CookieJar,
    cas_login_url: &str,
    base_url: &str,
) -> Result<(), AppError> {
    let start = Url::parse(cas_login_url)
        .map_err(|e| AppError::other(format!("无效的校园卡 SSO 登录地址：{e}")))?;
    let base =
        Url::parse(base_url).map_err(|e| AppError::other(format!("无效的校园卡地址：{e}")))?;
    let host = base
        .host_str()
        .map(str::to_ascii_lowercase)
        .ok_or_else(|| AppError::other("校园卡地址缺少主机名"))?;

    clear_session_cookies(jar, &host);

    let mut current = start;
    for _ in 0..MAX_REDIRECTS {
        let response = client.get(&current, jar, &[], false).await?;
        if let Some(location) = response.location() {
            let next = current.join(location).map_err(|e| {
                AppError::upstream(format!("无效的校园卡登录重定向地址 `{location}`：{e}"))
            })?;
            if let Some(token) = token_from_url(&next) {
                insert_token(jar, &host, token, base.scheme() == "https");
                return Ok(());
            }
            current = next;
            continue;
        }
        if response.status.is_success() {
            return Err(
                AppError::auth_required("校园卡系统登录失败，CAS 会话可能已失效")
                    .with_hint("运行 hust auth login"),
            );
        }
        return Err(AppError::upstream(format!(
            "校园卡系统登录返回 HTTP {}",
            response.status.as_u16()
        )));
    }

    Err(AppError::upstream("校园卡系统登录重定向次数过多"))
}

fn token_from_url(url: &Url) -> Option<String> {
    url.query_pairs()
        .find(|(key, _)| key == TOKEN_QUERY_KEY)
        .map(|(_, value)| value.into_owned())
        .filter(|value| !value.is_empty())
}

fn insert_token(jar: &mut CookieJar, host: &str, token: String, secure: bool) {
    jar.insert_cookie(StoredCookie {
        domain: host.to_owned(),
        path: TOKEN_COOKIE_PATH.to_owned(),
        name: TOKEN_COOKIE.to_owned(),
        value: token,
        secure,
        http_only: true,
        expired_at: None,
    });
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
        !(domain_matches(host, &cookie.domain)
            && ECARD_SESSION_COOKIES.contains(&cookie.name.as_str()))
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

    #[test]
    fn extracts_token_from_redirect_query() {
        let url = Url::parse(
            "http://ecard.m.hust.edu.cn:81/berserker-base/redirect?appId=12&synjones-auth=token%2Bvalue&visitor=1",
        )
        .expect("解析 URL");
        assert_eq!(token_from_url(&url).as_deref(), Some("token+value"));
    }

    #[test]
    fn ignores_redirect_without_token() {
        let url = Url::parse("http://ecard.m.hust.edu.cn:81/berserker-base/redirect?appId=12")
            .expect("解析 URL");
        assert!(token_from_url(&url).is_none());
    }
}
