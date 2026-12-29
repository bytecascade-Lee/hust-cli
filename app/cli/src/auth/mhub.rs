//! mhub.hust.edu.cn CAS 子系统会话

use crate::auth::subsystem::{CasLoginSpec, ClearScope, LoginStatus, login_redirecting};
use crate::error::AppError;
use crate::state::cookies::CookieJar;
use crate::state::http::HttpClient;

pub const MHUB_BASE_URL: &str = "https://mhub.hust.edu.cn";

/// 通过 CAS 获取 mhub 子系统会话（`JSESSIONID`）
pub const CAS_SERVICE_LOGIN_URL: &str = "https://pass.hust.edu.cn/cas/login?service=https%3A%2F%2Fmhub.hust.edu.cn%2Fcas%2Flogin%3FredirectUrl%3D%2FksapController%2FurlUserKs";

/// 空闲教室子系统（kxjsController）的 CAS 登录入口
pub const CAS_SERVICE_LOGIN_URL_KXJS: &str = "https://pass.hust.edu.cn/cas/login?service=https%3A%2F%2Fmhub.hust.edu.cn%2Fcas%2Flogin%3FredirectUrl%3D%2FkxjsController%2FurlUserKxjs";

pub const MHUB_SESSION_COOKIE: &str = "JSESSIONID";

/// 检查 Cookie 中是否已有未过期的 mhub `JSESSIONID`
pub fn has_session_cookie(jar: &CookieJar, mhub_base_url: &str) -> bool {
    jar.find_unexpired_for_url(mhub_base_url, MHUB_SESSION_COOKIE)
        .is_some()
}

pub async fn login_at(
    client: &HttpClient,
    jar: &mut CookieJar,
    cas_service_login_url: &str,
    mhub_base_url: &str,
) -> Result<(), AppError> {
    login_redirecting(
        client,
        jar,
        CasLoginSpec {
            display_name: "mhub 子系统",
            base_url: mhub_base_url,
            cas_login_url: cas_service_login_url,
            session_cookies: &[MHUB_SESSION_COOKIE],
            clear_cookies: &[],
            clear_scope: ClearScope::None,
            status: LoginStatus::Any,
        },
    )
    .await
}
