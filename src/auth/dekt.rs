//! dekt.hust.edu.cn 第二课堂成绩单会话
//!
//! 第二课堂不直接接受 CAS Cookie：先访问 `/2ke-backend/cas/login` 经 CAS 回调，
//! 后端会把登录令牌放在前端重定向地址的 `token` 查询参数中。令牌以私有 Cookie
//! 形式存入 `CookieJar`，由站点客户端读取后写入 `Authorization` 请求头。

use url::Url;

use crate::common::time::now;
use crate::error::AppError;
use crate::state::cookies::{CookieJar, StoredCookie};
use crate::state::http::HttpClient;

pub const DEKT_BASE_URL: &str = "https://dekt.hust.edu.cn";

/// 第二课堂 CAS 子系统登录入口
pub const CAS_SERVICE_LOGIN_URL: &str = "https://pass.hust.edu.cn/cas/login?service=https%3A%2F%2Fdekt.hust.edu.cn%2F2ke-backend%2Fcas%2Flogin";

/// 保存第二课堂登录令牌的私有 Cookie 名称
pub const TOKEN_COOKIE: &str = "__hust_cli_dekt_token";

/// 私有 Cookie 路径：避免随普通请求作为 Cookie 发送
const TOKEN_COOKIE_PATH: &str = "/__hust_cli";

const TOKEN_QUERY_KEY: &str = "token";
const DEKT_SESSION_COOKIES: [&str; 1] = [TOKEN_COOKIE];
const MAX_REDIRECTS: usize = 12;

/// 读取当前有效的第二课堂登录令牌
pub fn session_token(jar: &CookieJar, base_url: &str) -> Option<String> {
    jar.find_unexpired_for_url(base_url, TOKEN_COOKIE)
        .map(|cookie| cookie.value.clone())
}

/// 检查 Cookie 中是否已有未过期的第二课堂令牌
pub fn has_session_cookie(jar: &CookieJar, base_url: &str) -> bool {
    session_token(jar, base_url).is_some()
}

pub async fn login_at(
    client: &HttpClient,
    jar: &mut CookieJar,
    cas_login_url: &str,
    base_url: &str,
) -> Result<(), AppError> {
    let start = Url::parse(cas_login_url)
        .map_err(|e| AppError::other(format!("无效的第二课堂 CAS 登录地址：{e}")))?;
    let base =
        Url::parse(base_url).map_err(|e| AppError::other(format!("无效的第二课堂地址：{e}")))?;
    let host = base
        .host_str()
        .map(str::to_ascii_lowercase)
        .ok_or_else(|| AppError::other("第二课堂地址缺少主机名"))?;

    clear_session_cookies(jar, &host);

    let mut current = start;
    for _ in 0..MAX_REDIRECTS {
        let response = client.get(&current, jar, &[], false).await?;
        if let Some(location) = response.location() {
            let next = current.join(location).map_err(|e| {
                AppError::upstream(format!("无效的第二课堂登录重定向地址 `{location}`：{e}"))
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
                AppError::auth_required("第二课堂登录失败，CAS 会话可能已失效")
                    .with_hint("运行 hust auth login"),
            );
        }
        return Err(AppError::upstream(format!(
            "第二课堂登录返回 HTTP {}",
            response.status.as_u16()
        )));
    }

    Err(AppError::upstream("第二课堂登录重定向次数过多"))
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
    jar.remove_expired(now());
    jar.remove_for_host(host, &DEKT_SESSION_COOKIES);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_token_from_redirect_query() {
        let url = Url::parse("https://dekt.hust.edu.cn/login?token=token%2Bvalue&next=%2F")
            .expect("解析 URL");
        assert_eq!(token_from_url(&url).as_deref(), Some("token+value"));
    }

    #[test]
    fn ignores_redirect_without_token() {
        let url = Url::parse("https://dekt.hust.edu.cn/login?next=%2F").expect("解析重定向 URL");
        assert!(token_from_url(&url).is_none());
    }
}
