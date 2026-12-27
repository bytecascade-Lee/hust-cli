//! hubs.hust.edu.cn 业务接口公共层

pub mod schedule;

use serde::de::DeserializeOwned;

use crate::auth::hubs::{self as hubs_auth, HUBS_BASE_URL};
use crate::error::AppError;
use crate::providers::site::{AuthFailurePolicy, SiteAuth, SiteClient, SiteSpec};
use crate::state::cookies::CookieJar;
use crate::state::http::HttpClient;

const HUBS_REFERER_PATH: &str = "/basicInformation/scheduleInformation/index";

fn request_headers(spec: &SiteSpec, jar: &CookieJar) -> Vec<(String, String)> {
    let base = spec.base_url.trim_end_matches('/');
    let mut headers = vec![
        (
            "Accept".to_owned(),
            "application/json, text/plain, */*".to_owned(),
        ),
        ("Referer".to_owned(), format!("{base}{HUBS_REFERER_PATH}")),
    ];
    if let Some(token) = hubs_auth::xsrf_token(jar, &spec.base_url) {
        headers.push(("x-xsrf-token".to_owned(), token));
    }
    headers
}

/// 创建 hubs 站点客户端
pub fn site<'a>(client: &'a HttpClient, jar: &'a mut CookieJar) -> SiteClient<'a> {
    site_with(client, jar, HUBS_BASE_URL)
}

/// 创建指定地址的 hubs 站点客户端，供测试与自定义入口使用
pub fn site_with<'a>(
    client: &'a HttpClient,
    jar: &'a mut CookieJar,
    base_url: &str,
) -> SiteClient<'a> {
    SiteClient::new(
        client,
        jar,
        SiteSpec::new(
            "hubs",
            base_url,
            "",
            SiteAuth::Hubs,
            AuthFailurePolicy::MARKUP,
        )
        .with_header_builder(request_headers),
    )
}

/// 发送需要 hubs 会话的 GET 请求并反序列化 JSON
pub(crate) async fn get_json<T: DeserializeOwned>(
    site: &mut SiteClient<'_>,
    path: &str,
    query: &[(&str, &str)],
) -> Result<T, AppError> {
    site.get_json(path, query, &[]).await
}
