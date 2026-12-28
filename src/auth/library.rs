//! lib.hust.edu.cn 图书馆借阅子系统 CAS 会话

use crate::auth::subsystem::{CasLoginSpec, ClearScope, LoginStatus, login_redirecting};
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
    jar.find_unexpired_for_url(base_url, LIBRARY_SESSION_COOKIE)
        .is_some()
}

pub async fn login_at(
    client: &HttpClient,
    jar: &mut CookieJar,
    cas_login_url: &str,
    base_url: &str,
) -> Result<(), AppError> {
    login_redirecting(
        client,
        jar,
        CasLoginSpec {
            display_name: "图书馆",
            base_url,
            cas_login_url,
            session_cookies: &[LIBRARY_SESSION_COOKIE],
            clear_cookies: SESSION_COOKIE_NAMES,
            clear_scope: ClearScope::Host,
            status: LoginStatus::SuccessOrRedirect,
        },
    )
    .await
}
