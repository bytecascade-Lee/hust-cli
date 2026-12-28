//! register.hust.edu.cn 学期注册子系统 CAS 会话

use crate::auth::subsystem::{CasLoginSpec, ClearScope, LoginStatus, login_redirecting};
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
    jar.find_unexpired_for_url(base_url, REGISTER_SESSION_COOKIE)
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
            display_name: "学期注册系统",
            base_url,
            cas_login_url,
            session_cookies: &[REGISTER_SESSION_COOKIE],
            clear_cookies: &[REGISTER_SESSION_COOKIE],
            clear_scope: ClearScope::Host,
            status: LoginStatus::SuccessOrRedirect,
        },
    )
    .await
}
