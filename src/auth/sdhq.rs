//! sdhq.hust.edu.cn CAS 子系统会话

use url::Url;

use crate::error::AppError;
use crate::state::cookies::CookieJar;
use crate::state::http::HttpClient;

pub const SDHQ_BASE_URL: &str = "http://sdhq.hust.edu.cn";

/// 电费页面使用的移动端企业微信 UA
pub const MOBILE_USER_AGENT: &str = "Mozilla/5.0 (Linux; Android 16; 23117RK66C Build/BP2A.250605.031.A3; wv) AppleWebKit/537.36 (KHTML, like Gecko) Version/4.0 Chrome/138.0.7204.180 Mobile Safari/537.36 XWEB/1380347 MMWEBSDK/20250205 MMWEBID/9781 wxwork/5.0.9 MicroMessenger/7.0.1 NetType/4G Language/en Lang=en ColorScheme/Dark wwmver/3.26.509.642";

pub const CAS_SERVICE_LOGIN_URL: &str = "https://pass.hust.edu.cn/cas/login?service=http%3A%2F%2Fsdhq.hust.edu.cn%2FMobileUtilityPay%2Fcas%2Fneusoftcas.aspx";

/// 检查 Cookie 中是否已有 sdhq 会话
pub fn has_session_cookie(jar: &CookieJar, sdhq_base_url: &str) -> bool {
    let Ok(base) = Url::parse(sdhq_base_url) else {
        return false;
    };
    let Some(host) = base.host_str() else {
        return false;
    };
    jar.has_cookies_for_host(host)
}

/// 使用已保存的 CAS 会话建立 sdhq 子系统会话
pub async fn login(client: &HttpClient, jar: &mut CookieJar) -> Result<(), AppError> {
    login_at(client, jar, CAS_SERVICE_LOGIN_URL, SDHQ_BASE_URL).await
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
