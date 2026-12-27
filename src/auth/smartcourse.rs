//! smartcourse.hust.edu.cn CAS 子系统会话

use url::Url;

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
    let Ok(base) = Url::parse(base_url) else {
        return false;
    };
    let Some(host) = base.host_str() else {
        return false;
    };
    SESSION_COOKIE_NAMES
        .iter()
        .any(|name| jar.find_unexpired(host, name).is_some())
}

/// 使用已保存的 CAS 会话换取 smartcourse 子系统会话
pub async fn login(client: &HttpClient, jar: &mut CookieJar) -> Result<(), AppError> {
    login_at(client, jar, CAS_SERVICE_LOGIN_URL, SMARTCOURSE_BASE_URL).await
}

pub async fn login_at(
    client: &HttpClient,
    jar: &mut CookieJar,
    cas_service_login_url: &str,
    smartcourse_base_url: &str,
) -> Result<(), AppError> {
    let url = Url::parse(cas_service_login_url)
        .map_err(|e| AppError::other(format!("无效的 CAS 子系统登录地址：{e}")))?;
    // 清除旧会话，避免 CAS 已失效时仍被旧 Cookie 误判为登录成功
    jar.cookies
        .retain(|cookie| !SESSION_COOKIE_NAMES.contains(&cookie.name.as_str()));

    let response = client.get(&url, jar, &[], true).await?;
    if !response.status.is_success() {
        return Err(AppError::upstream(format!(
            "smartcourse 子系统登录返回 HTTP {}",
            response.status.as_u16()
        )));
    }

    if !has_session_cookie(jar, smartcourse_base_url) {
        return Err(
            AppError::auth_required("smartcourse 子系统登录失败，CAS 会话可能已失效")
                .with_hint("运行 hust auth login"),
        );
    }
    Ok(())
}
