use assert_cmd::Command;
use hust_cli_rs::auth::ecard as ecard_auth;
use hust_cli_rs::providers::ecard;
use hust_cli_rs::state::cookies::{CookieJar, StoredCookie};
use hust_cli_rs::state::http::HttpClient;
use wiremock::matchers::{header_regex, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

mod common;

use common::fixtures::fixture;

async fn mount_ecard_sso(server: &MockServer, token: &str) {
    let base = server.uri();
    Mock::given(method("GET"))
        .and(path("/ecard-login-start"))
        .respond_with(
            ResponseTemplate::new(302)
                .insert_header("Location", format!("{base}/cas/login?service=ecard")),
        )
        .mount(server)
        .await;
    Mock::given(method("GET"))
        .and(path("/cas/login"))
        .respond_with(
            ResponseTemplate::new(302)
                .insert_header("Location", format!("{base}/ecard-callback?ticket=ST-1")),
        )
        .mount(server)
        .await;
    Mock::given(method("GET"))
        .and(path("/ecard-callback"))
        .and(query_param("ticket", "ST-1"))
        .respond_with(
            ResponseTemplate::new(302)
                .insert_header("Location", format!("{base}/ecard-callback"))
                .insert_header("Set-Cookie", "SESSION=ecard-session; Path=/"),
        )
        .mount(server)
        .await;
    Mock::given(method("GET"))
        .and(path("/ecard-callback"))
        .and(header_regex("cookie", "SESSION=ecard-session"))
        .respond_with(
            ResponseTemplate::new(302)
                .insert_header(
                    "Location",
                    format!(
                        "{base}/berserker-base/redirect?appId=12&type=app&loginFrom=h5&synAccessSource=h5&synjones-auth={token}"
                    ),
                )
                .insert_header("Set-Cookie", "TGC=ecard-tgc; Path=/"),
        )
        .mount(server)
        .await;
}

async fn mount_bill_page(server: &MockServer, token: &str) {
    Mock::given(method("GET"))
        .and(path("/berserker-search/search/personal/turnover"))
        .and(query_param("size", "8"))
        .and(query_param("current", "1"))
        .and(query_param("orderBy", "jndatetime"))
        .and(query_param("synAccessSource", "h5"))
        .and(header_regex("synjones-auth", &format!("bearer {token}")))
        .and(header_regex("synAccessSource", "h5"))
        .respond_with(
            ResponseTemplate::new(200).set_body_string(fixture("ecard/turnover_page.json")),
        )
        .mount(server)
        .await;
}

fn insert_token_cookie(jar: &mut CookieJar, base_url: &str, value: &str) {
    let domain = url::Url::parse(base_url)
        .expect("解析 mock 地址")
        .host_str()
        .expect("存在主机名")
        .to_owned();
    jar.insert_cookie(StoredCookie {
        domain,
        path: "/__hust_cli".to_owned(),
        name: ecard_auth::TOKEN_COOKIE.to_owned(),
        value: value.to_owned(),
        secure: false,
        http_only: true,
        expired_at: None,
    });
}

#[tokio::test]
async fn fetches_bill_page_after_cas_login() {
    let server = MockServer::start().await;
    let base = server.uri();
    mount_ecard_sso(&server, "token-1").await;
    mount_bill_page(&server, "token-1").await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    let login_url = format!("{base}/ecard-login-start");
    let mut site = ecard::site_with(&client, &mut jar, &base, &login_url);

    let page = ecard::fetch_page(&mut site, 1, 8).await.expect("查询账单");
    assert_eq!(page.current, 1);
    assert_eq!(page.size, 8);
    assert_eq!(page.total, 1621);
    assert_eq!(page.pages, 203);
    assert_eq!(page.records.len(), 8);

    let first = &page.records[0];
    assert_eq!(first.turnover_type, "消费");
    assert_eq!(first.summary, "示例商户1");
    assert_eq!(first.amount.to_string(), "10.00");
    assert_eq!(
        first.balance.as_ref().map(ToString::to_string).as_deref(),
        Some("100.00")
    );
    assert_eq!(first.order_id.as_deref(), Some("ORDER0001"));
    assert_eq!(first.pay_name.as_deref(), Some("电子账户消费"));
    assert_eq!(first.consume_type.as_deref(), Some("手机NFC"));
    assert_eq!(first.location.as_deref(), Some("1-101"));
    assert_eq!(first.remark.as_deref(), Some("示例备注"));

    let second = &page.records[1];
    assert_eq!(second.turnover_type, "消费");
    assert_eq!(second.summary, "示例商户2");
    assert_eq!(second.amount.to_string(), "11.00");
    assert_eq!(second.consume_type.as_deref(), Some("手机NFC"));
    assert_eq!(second.location.as_deref(), Some("1-102"));

    assert!(ecard_auth::has_session_cookie(&jar, &base));
    let api_url = url::Url::parse(&format!(
        "{base}/berserker-search/search/personal/turnover?size=8&current=1"
    ))
    .expect("API 地址");
    let cookie = jar.header_for(&api_url).unwrap_or_default();
    assert!(
        !cookie.contains(ecard_auth::TOKEN_COOKIE),
        "私有令牌 Cookie 不应随请求发送：{cookie}"
    );
}

#[tokio::test]
async fn relogs_in_when_token_is_rejected() {
    let server = MockServer::start().await;
    let base = server.uri();
    mount_ecard_sso(&server, "token-2").await;

    Mock::given(method("GET"))
        .and(path("/berserker-search/search/personal/turnover"))
        .and(header_regex("synjones-auth", "bearer old-token"))
        .respond_with(
            ResponseTemplate::new(401).set_body_string(r#"{"code":401,"message":"请求未授权"}"#),
        )
        .mount(&server)
        .await;
    mount_bill_page(&server, "token-2").await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    insert_token_cookie(&mut jar, &base, "old-token");
    let login_url = format!("{base}/ecard-login-start");
    let mut site = ecard::site_with(&client, &mut jar, &base, &login_url);

    let page = ecard::fetch_page(&mut site, 1, 8)
        .await
        .expect("重新登录后查询账单");
    assert_eq!(page.records.len(), 8);
    assert!(ecard_auth::session_token(&jar, &base).as_deref() == Some("token-2"));
}

#[test]
fn bill_help_lists_pagination_options() {
    let output = Command::cargo_bin("hust")
        .expect("hust 二进制")
        .args(["bill", "--help"])
        .output()
        .expect("运行 hust");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("--page"), "stdout: {stdout}");
    assert!(stdout.contains("--size"), "stdout: {stdout}");
    assert!(stdout.contains("--full"), "stdout: {stdout}");
}

#[test]
fn bill_rejects_invalid_page_and_size() {
    let page = Command::cargo_bin("hust")
        .expect("hust 二进制")
        .args(["bill", "--page", "0"])
        .output()
        .expect("运行 hust");
    assert_eq!(page.status.code(), Some(2));

    let size = Command::cargo_bin("hust")
        .expect("hust 二进制")
        .args(["bill", "--size", "1001"])
        .output()
        .expect("运行 hust");
    assert_eq!(size.status.code(), Some(2));
}
