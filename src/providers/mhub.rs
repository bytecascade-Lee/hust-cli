//! mhub.hust.edu.cn 业务接口公共层

pub mod exam;
pub mod free_room;
pub mod grade;
pub mod school_course;

use crate::auth::mhub::{CAS_SERVICE_LOGIN_URL, CAS_SERVICE_LOGIN_URL_KXJS, MHUB_BASE_URL};
use crate::providers::site::{AuthFailurePolicy, SiteAuth, SiteClient, SiteSpec};
use crate::state::cookies::CookieJar;
use crate::state::http::HttpClient;

/// 创建 mhub 站点客户端，使用默认地址与 CAS 登录入口
pub fn site<'a>(client: &'a HttpClient, jar: &'a mut CookieJar) -> SiteClient<'a> {
    site_with(client, jar, MHUB_BASE_URL, CAS_SERVICE_LOGIN_URL)
}

/// 创建空闲教室子系统（kxjsController）的站点客户端
pub(crate) fn site_kxjs<'a>(client: &'a HttpClient, jar: &'a mut CookieJar) -> SiteClient<'a> {
    site_with(client, jar, MHUB_BASE_URL, CAS_SERVICE_LOGIN_URL_KXJS)
}

/// 创建指定地址的 mhub 站点客户端，供测试与自定义入口使用
pub fn site_with<'a>(
    client: &'a HttpClient,
    jar: &'a mut CookieJar,
    base_url: &str,
    cas_login_url: &str,
) -> SiteClient<'a> {
    let referer = format!(
        "{}/ksapController/urlUserKs",
        base_url.trim_end_matches('/')
    );
    let spec = SiteSpec::new(
        "mhub",
        base_url,
        cas_login_url,
        SiteAuth::Mhub,
        AuthFailurePolicy::MARKUP,
    )
    .with_default_headers([
        ("Accept", "application/json, text/plain, */*"),
        ("Referer", referer.as_str()),
    ])
    .with_post_content_type("application/json;charset=UTF-8");
    SiteClient::new(client, jar, spec)
}
