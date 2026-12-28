use hust_cli_rs::providers::hkwxy;
use hust_cli_rs::state::cookies::{CookieJar, StoredCookie};
use hust_cli_rs::state::http::HttpClient;
use wiremock::matchers::{header_regex, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

mod common;

use common::fixtures::fixture;

async fn mount_hkwxy_login(server: &MockServer) {
    let base = server.uri();
    Mock::given(method("GET"))
        .and(path("/cas/login"))
        .respond_with(
            ResponseTemplate::new(302)
                .insert_header("Location", format!("{base}/tp_up/v2?m=up&ticket=ST-1")),
        )
        .mount(server)
        .await;
    Mock::given(method("GET"))
        .and(path("/tp_up/v2"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header(
                    "Set-Cookie",
                    "JSESSIONID=session-new; Path=/tp_up; HttpOnly",
                )
                .set_body_string("<html><title>智慧华中大</title></html>"),
        )
        .mount(server)
        .await;
}

fn insert_session_cookie(jar: &mut CookieJar, base_url: &str, value: &str) {
    let domain = url::Url::parse(base_url)
        .expect("解析 mock 地址")
        .host_str()
        .expect("存在主机名")
        .to_owned();
    jar.insert_cookie(StoredCookie {
        domain,
        path: "/tp_up".to_owned(),
        name: "JSESSIONID".to_owned(),
        value: value.to_owned(),
        secure: false,
        http_only: true,
        expired_at: None,
    });
}

#[tokio::test]
async fn fetches_net_plan_after_cas_login() {
    let server = MockServer::start().await;
    let base = server.uri();
    mount_hkwxy_login(&server).await;

    Mock::given(method("GET"))
        .and(path("/tp_up/apps/campusNetwork/servicePlan"))
        .and(query_param("item_id", "undefined"))
        .and(header_regex("cookie", "JSESSIONID=session-new"))
        .respond_with(
            ResponseTemplate::new(200).set_body_string(fixture("hkwxy/service_plan.html")),
        )
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    let mut site = hkwxy::site_with(&client, &mut jar, &base, &format!("{base}/cas/login"));

    let plan = hkwxy::fetch_plan(&mut site).await.expect("查询校园网套餐");
    assert_eq!(plan.plan.as_deref(), Some("流量计费套餐"));
    assert_eq!(plan.balance.expect("余额").to_string(), "0.01");
    assert_eq!(plan.expires_on.expect("到期时间").to_string(), "2001-12-31");
    assert_eq!(plan.usages.len(), 3);
    assert_eq!(plan.usages[0].name, "免费流量");
    assert_eq!(
        plan.usages[0]
            .used
            .as_ref()
            .map(ToString::to_string)
            .as_deref(),
        Some("17.56G")
    );
    assert_eq!(
        plan.usages[0]
            .remaining
            .as_ref()
            .map(ToString::to_string)
            .as_deref(),
        Some("2.44G")
    );
    assert_eq!(
        plan.usages[0]
            .total
            .as_ref()
            .map(ToString::to_string)
            .as_deref(),
        Some("20.00G")
    );
    assert_eq!(plan.usages[2].name, "不限使用流量");
    assert!(plan.usages[2].remaining.is_none());
    assert!(plan.usages[2].total.is_none());
    assert!(hust_cli_rs::auth::hkwxy::has_session_cookie(&jar, &base));
}

#[tokio::test]
async fn relogs_in_when_plan_request_redirects_to_cas() {
    let server = MockServer::start().await;
    let base = server.uri();
    mount_hkwxy_login(&server).await;

    Mock::given(method("GET"))
        .and(path("/tp_up/apps/campusNetwork/servicePlan"))
        .and(header_regex("cookie", "JSESSIONID=session-old"))
        .respond_with(ResponseTemplate::new(302).insert_header(
            "Location",
            format!("{base}/pass.hust.edu.cn/cas/login?service=x"),
        ))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/tp_up/apps/campusNetwork/servicePlan"))
        .and(header_regex("cookie", "JSESSIONID=session-new"))
        .respond_with(
            ResponseTemplate::new(200).set_body_string(fixture("hkwxy/service_plan.html")),
        )
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    insert_session_cookie(&mut jar, &base, "session-old");
    let mut site = hkwxy::site_with(&client, &mut jar, &base, &format!("{base}/cas/login"));

    let plan = hkwxy::fetch_plan(&mut site)
        .await
        .expect("重新登录后查询校园网套餐");
    assert_eq!(plan.plan.as_deref(), Some("流量计费套餐"));
    assert!(hust_cli_rs::auth::hkwxy::has_session_cookie(&jar, &base));
}
