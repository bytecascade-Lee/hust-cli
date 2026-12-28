//! smartcourse.hust.edu.cn CAS 子系统会话

use crate::auth::subsystem::{CasLoginSpec, ClearScope, LoginStatus, login_redirecting};
use crate::error::AppError;
use crate::state::cookies::CookieJar;
use crate::state::http::HttpClient;

pub const SMARTCOURSE_BASE_URL: &str = "https://smartcourse.hust.edu.cn";

/// 通过 CAS 登录智慧课程平台（服务票据绑定到 smartcourse 的 SSO 入口）
pub const CAS_SERVICE_LOGIN_URL: &str = "https://pass.hust.edu.cn/cas/login?service=http%3A%2F%2Fsmartcourse.hust.edu.cn%2Ffyportal-smartcourse%2Fsso%2Fhust";

/// smartcourse 会话 Cookie 名称
pub const SMARTCOURSE_SESSION_COOKIE: &str = "fanyamoocs";

const SESSION_COOKIE_NAMES: [&str; 2] = [SMARTCOURSE_SESSION_COOKIE, "fanyaportal_jsessionid"];

/// 检查 Cookie 中是否已有未过期的 smartcourse 会话 Cookie
pub fn has_session_cookie(jar: &CookieJar, base_url: &str) -> bool {
    SESSION_COOKIE_NAMES
        .iter()
        .any(|name| jar.find_unexpired_for_url(base_url, name).is_some())
}

pub async fn login_at(
    client: &HttpClient,
    jar: &mut CookieJar,
    cas_service_login_url: &str,
    smartcourse_base_url: &str,
) -> Result<(), AppError> {
    login_redirecting(
        client,
        jar,
        CasLoginSpec {
            display_name: "smartcourse 子系统",
            base_url: smartcourse_base_url,
            cas_login_url: cas_service_login_url,
            session_cookies: &SESSION_COOKIE_NAMES,
            clear_cookies: &SESSION_COOKIE_NAMES,
            clear_scope: ClearScope::AllHosts,
            status: LoginStatus::Success,
        },
    )
    .await
}
