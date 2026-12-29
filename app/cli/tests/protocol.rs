use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use hust_cli_rs::auth::cas::{check_login_status_at, complete_login, poll_qr_at};
use hust_cli_rs::error::ErrorKind;
use hust_cli_rs::state::cookies::CookieJar;
use hust_cli_rs::state::http::HttpClient;
use jiff::Timestamp;
use url::Url;
use uuid::Uuid;
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, Request, ResponseTemplate};

mod common;

use common::fixtures::fixture;

const UUID_SIMPLE: &str = "0123456789abcdef0123456789abcdef";

fn test_uuid() -> Uuid {
    Uuid::parse_str(UUID_SIMPLE).expect("解析测试 UUID")
}

fn ts(seconds: i64) -> Timestamp {
    Timestamp::from_second(seconds).expect("构造测试时间戳")
}

#[tokio::test]
async fn polls_until_scan_returns_redirect_url() {
    let server = MockServer::start().await;
    let calls = Arc::new(AtomicU32::new(0));
    let calls_in_mock = Arc::clone(&calls);
    Mock::given(method("GET"))
        .and(path("/cas/checkQRCodeScan"))
        .and(query_param("uuid", UUID_SIMPLE))
        .respond_with(move |_req: &Request| {
            let n = calls_in_mock.fetch_add(1, Ordering::SeqCst);
            if n < 2 {
                ResponseTemplate::new(200).set_body_string("")
            } else {
                ResponseTemplate::new(200).set_body_string(fixture("cas/qr_check_scanned.json"))
            }
        })
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    let url = format!("{}/cas/checkQRCodeScan", server.uri());
    let redirect = poll_qr_at(
        &client,
        &mut jar,
        &url,
        &test_uuid(),
        Duration::from_millis(1),
        5,
    )
    .await
    .expect("轮询成功");

    assert_eq!(redirect, "https://one.hust.edu.cn/done");
    assert_eq!(calls.load(Ordering::SeqCst), 3);

    let requests = server.received_requests().await.expect("记录请求");
    assert_eq!(requests.len(), 3);
    assert_eq!(
        requests[0]
            .headers
            .get("x-requested-with")
            .and_then(|v| v.to_str().ok()),
        Some("XMLHttpRequest")
    );
    assert_eq!(
        requests[0]
            .headers
            .get("referer")
            .and_then(|v| v.to_str().ok()),
        Some("https://pass.hust.edu.cn/cas/login")
    );
}

#[tokio::test]
async fn poll_timeout_returns_interactive_error() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_string(""))
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    let url = format!("{}/cas/checkQRCodeScan", server.uri());
    let err = poll_qr_at(
        &client,
        &mut jar,
        &url,
        &test_uuid(),
        Duration::from_millis(1),
        2,
    )
    .await
    .expect_err("应当超时");

    assert_eq!(err.kind(), ErrorKind::InteractiveRequired);
}

#[tokio::test]
async fn invalid_qr_check_body_is_upstream_error() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .respond_with(ResponseTemplate::new(200).set_body_string(fixture("common/login.html")))
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    let url = format!("{}/cas/checkQRCodeScan", server.uri());
    let err = poll_qr_at(
        &client,
        &mut jar,
        &url,
        &test_uuid(),
        Duration::from_millis(1),
        2,
    )
    .await
    .expect_err("应当返回上游错误");

    assert_eq!(err.kind(), ErrorKind::Upstream);
}

#[tokio::test]
async fn complete_login_follows_redirects_and_harvests_cookies() {
    let server = MockServer::start().await;
    let base = server.uri();
    Mock::given(method("GET"))
        .and(path("/cas/complete"))
        .respond_with(
            ResponseTemplate::new(302)
                .insert_header("Location", "/cas/final")
                .insert_header("Set-Cookie", "TGC=ticket-123; Path=/; HttpOnly"),
        )
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/cas/final"))
        .respond_with(ResponseTemplate::new(200).set_body_string(fixture("common/done.txt")))
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    complete_login(&client, &mut jar, &format!("{base}/cas/complete"))
        .await
        .expect("完成登录");

    assert_eq!(jar.cookies.len(), 1);
    assert_eq!(jar.cookies[0].name, "TGC");
    assert_eq!(jar.cookies[0].value, "ticket-123");

    let requests = server.received_requests().await.expect("记录请求");
    let final_request = requests
        .iter()
        .find(|req| req.url.path() == "/cas/final")
        .expect("记录最后一跳");
    assert_eq!(
        final_request
            .headers
            .get("cookie")
            .and_then(|v| v.to_str().ok()),
        Some("TGC=ticket-123")
    );
}

#[tokio::test]
async fn status_check_detects_valid_session_and_sends_cookie() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/cas/login"))
        .respond_with(
            ResponseTemplate::new(302).insert_header("Location", "https://one.hust.edu.cn/portal"),
        )
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let login_url = format!("{}/cas/login", server.uri());
    let mut jar = CookieJar::new();
    jar.ingest_set_cookie_at(
        &Url::parse(&login_url).expect("解析 URL"),
        "TGC=ticket-123; Path=/",
        ts(1_000),
    );

    let valid = check_login_status_at(&client, &mut jar, &login_url)
        .await
        .expect("检查登录状态");
    assert!(valid);

    let requests = server.received_requests().await.expect("记录请求");
    assert_eq!(
        requests[0]
            .headers
            .get("cookie")
            .and_then(|v| v.to_str().ok()),
        Some("TGC=ticket-123")
    );
}

#[tokio::test]
async fn status_check_rejects_login_page_response() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/cas/login"))
        .respond_with(ResponseTemplate::new(200).set_body_string(fixture("common/login.html")))
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    let login_url = format!("{}/cas/login", server.uri());
    let valid = check_login_status_at(&client, &mut jar, &login_url)
        .await
        .expect("检查登录状态");
    assert!(!valid);
}
