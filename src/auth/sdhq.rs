//! sdhq.hust.edu.cn CAS 子系统会话

use url::Url;

use crate::error::AppError;
use crate::state::cookies::CookieJar;
use crate::state::http::HttpClient;

pub const SDHQ_BASE_URL: &str = "http://sdhq.hust.edu.cn";

/// 电费页面使用的移动端企业微信 UA
pub const MOBILE_USER_AGENT: &str = "Mozilla/5.0 (Linux; Android 16; 23117RK66C Build/BP2A.250605.031.A3; wv) AppleWebKit/537.36 (KHTML, like Gecko) Version/4.0 Chrome/138.0.7204.180 Mobile Safari/537.36 XWEB/1380347 MMWEBSDK/20250205 MMWEBID/9781 wxwork/5.0.9 MicroMessenger/7.0.1 NetType/4G Language/en Lang=en ColorScheme/Dark wwmver/3.26.509.642";

pub const CAS_SERVICE_LOGIN_URL: &str = "https://pass.hust.edu.cn/cas/login?service=http%3A%2F%2Fsdhq.hust.edu.cn%2FMobileUtilityPay%2Fcas%2Fneusoftcas.aspx";

/// sdhq 会话 Cookie 名称
pub const SDHQ_SESSION_COOKIE: &str = "ASP.NET_SessionId";

/// 检查 Cookie 中是否已有未过期的 sdhq 会话
pub fn has_session_cookie(jar: &CookieJar, sdhq_base_url: &str) -> bool {
    jar.find_unexpired_for_url(sdhq_base_url, SDHQ_SESSION_COOKIE)
        .is_some()
}

pub async fn login_at(
    client: &HttpClient,
    jar: &mut CookieJar,
    cas_service_login_url: &str,
    sdhq_base_url: &str,
) -> Result<(), AppError> {
    let cas_url = Url::parse(cas_service_login_url)
        .map_err(|e| AppError::other(format!("无效的 CAS 服务登录地址：{e}")))?;
    let headers = [("User-Agent", MOBILE_USER_AGENT)];

    let expected_host = Url::parse(sdhq_base_url)
        .ok()
        .and_then(|url| url.host_str().map(str::to_ascii_lowercase));

    // 清除旧会话，避免服务端会话失效时仍被旧 Cookie 误判为登录成功
    jar.remove_for_url(sdhq_base_url, &[SDHQ_SESSION_COOKIE]);

    let response = client.get(&cas_url, jar, &headers, false).await?;
    if let Some(location) = response.location() {
        let target = cas_url
            .join(location)
            .map_err(|e| AppError::upstream(format!("无效的 CAS 跳转地址 `{location}`：{e}")))?;
        if target.host_str().map(str::to_ascii_lowercase) == expected_host {
            client.get(&target, jar, &headers, false).await?;
        }
    }

    if !has_session_cookie(jar, sdhq_base_url) {
        return Err(
            AppError::auth_required("sdhq 子系统登录失败，CAS 会话可能已失效")
                .with_hint("运行 hust auth login"),
        );
    }
    Ok(())
}
