//! mhub.hust.edu.cn CAS 子系统会话

use url::Url;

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
    let Ok(base) = Url::parse(mhub_base_url) else {
        return false;
    };
    let Some(host) = base.host_str() else {
        return false;
    };
    jar.find_unexpired(host, MHUB_SESSION_COOKIE).is_some()
}

/// 使用已保存的 CAS 会话换取 mhub 子系统会话
pub async fn login(client: &HttpClient, jar: &mut CookieJar) -> Result<(), AppError> {
    login_at(client, jar, CAS_SERVICE_LOGIN_URL, MHUB_BASE_URL).await
}

pub async fn login_at(
    client: &HttpClient,
    jar: &mut CookieJar,
    cas_service_login_url: &str,
    mhub_base_url: &str,
) -> Result<(), AppError> {
    let url = Url::parse(cas_service_login_url)
        .map_err(|e| AppError::other(format!("无效的 CAS 子系统登录地址：{e}")))?;
    client.get(&url, jar, &[], true).await?;

    if !has_session_cookie(jar, mhub_base_url) {
        return Err(
            AppError::auth_required("mhub 子系统登录失败，CAS 会话可能已失效")
                .with_hint("运行 hust auth login"),
        );
    }
    Ok(())
}
