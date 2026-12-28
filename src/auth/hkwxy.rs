//! hkwxy.hust.edu.cn 校园网 CAS 子系统会话

use crate::auth::subsystem::{CasLoginSpec, ClearScope, LoginStatus, login_redirecting};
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
    jar.find_unexpired_for_url(base_url, HKWXY_SESSION_COOKIE)
        .is_some()
}

pub async fn login_at(
    client: &HttpClient,
    jar: &mut CookieJar,
    cas_service_login_url: &str,
    base_url: &str,
) -> Result<(), AppError> {
    login_redirecting(
        client,
        jar,
        CasLoginSpec {
            display_name: "校园网门户",
            base_url,
            cas_login_url: cas_service_login_url,
            session_cookies: &[HKWXY_SESSION_COOKIE],
            clear_cookies: &[HKWXY_SESSION_COOKIE],
            clear_scope: ClearScope::Host,
            status: LoginStatus::Success,
        },
    )
    .await
}
