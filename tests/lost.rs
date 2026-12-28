use assert_cmd::Command;
use hust_cli_rs::providers::{hkwxy, lost};
use hust_cli_rs::state::cookies::{CookieJar, StoredCookie};
use hust_cli_rs::state::http::HttpClient;
use wiremock::matchers::{body_string_contains, header_regex, method, path};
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
async fn fetches_missing_items_after_cas_login() {
    let server = MockServer::start().await;
    let base = server.uri();
    mount_hkwxy_login(&server).await;

    Mock::given(method("POST"))
        .and(path("/tp_up/apps/lost/getInfopc"))
        .and(header_regex("cookie", "JSESSIONID=session-new"))
        .and(body_string_contains(r#""SEARCH_CONTENT":"校园卡""#))
        .and(body_string_contains(r#""STATUS":"0""#))
        .and(body_string_contains(r#""TYPE":"0""#))
        .and(body_string_contains(r#""pageNum":1"#))
        .and(body_string_contains(r#""pageSize":12"#))
        .respond_with(ResponseTemplate::new(200).set_body_string(fixture("lost/missing.json")))
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    let mut site = hkwxy::site_with(&client, &mut jar, &base, &format!("{base}/cas/login"));

    let page = lost::fetch_page(
        &mut site,
        lost::LostScope::Missing(lost::LostStatus::Active),
        "校园卡",
        1,
        12,
    )
    .await
    .expect("查询丢失启事");
    assert_eq!(page.total, 2);
    assert_eq!(page.pages, 1);
    assert_eq!(page.items.len(), 2);
    assert_eq!(page.items[0].kind, lost::LostKind::Missing);
    assert_eq!(page.items[0].status, lost::LostStatus::Active);
    assert_eq!(page.items[0].name, "示例物品甲");
    assert_eq!(
        page.items[0].time.expect("时间").to_string(),
        "2026-01-01T00:00:00"
    );
    assert!(hust_cli_rs::auth::hkwxy::has_session_cookie(&jar, &base));
}

#[tokio::test]
async fn fetches_found_and_mine_pages() {
    let server = MockServer::start().await;
    let base = server.uri();
    mount_hkwxy_login(&server).await;

    Mock::given(method("POST"))
        .and(path("/tp_up/apps/lost/getInfopc"))
        .and(body_string_contains(r#""STATUS":"1""#))
        .and(body_string_contains(r#""TYPE":"1""#))
        .respond_with(ResponseTemplate::new(200).set_body_string(fixture("lost/found.json")))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/tp_up/apps/lost/getInfopc"))
        .and(body_string_contains(r#""SEARCH_CONTENT":"""#))
        .and(body_string_contains(r#""pageNum":1"#))
        .respond_with(ResponseTemplate::new(200).set_body_string(fixture("lost/mine.json")))
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    let mut site = hkwxy::site_with(&client, &mut jar, &base, &format!("{base}/cas/login"));

    let found = lost::fetch_page(
        &mut site,
        lost::LostScope::Found(lost::LostStatus::Closed),
        "",
        1,
        12,
    )
    .await
    .expect("查询招领启事");
    assert_eq!(found.total, 1);
    assert_eq!(found.items[0].kind, lost::LostKind::Found);
    assert_eq!(found.items[0].name, "示例物品丙");

    let mine = lost::fetch_page(&mut site, lost::LostScope::Mine, "", 1, 12)
        .await
        .expect("查询我的失物招领");
    assert_eq!(mine.total, 2);
    assert_eq!(mine.items[0].kind, lost::LostKind::Missing);
    assert_eq!(mine.items[1].kind, lost::LostKind::Found);
    assert_eq!(mine.items[1].status, lost::LostStatus::Closed);
}

#[tokio::test]
async fn relogs_in_when_lost_request_redirects_to_cas() {
    let server = MockServer::start().await;
    let base = server.uri();
    mount_hkwxy_login(&server).await;

    Mock::given(method("POST"))
        .and(path("/tp_up/apps/lost/getInfopc"))
        .and(header_regex("cookie", "JSESSIONID=session-old"))
        .respond_with(ResponseTemplate::new(302).insert_header(
            "Location",
            format!("{base}/pass.hust.edu.cn/cas/login?service=x"),
        ))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/tp_up/apps/lost/getInfopc"))
        .and(header_regex("cookie", "JSESSIONID=session-new"))
        .respond_with(ResponseTemplate::new(200).set_body_string(fixture("lost/missing.json")))
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    insert_session_cookie(&mut jar, &base, "session-old");
    let mut site = hkwxy::site_with(&client, &mut jar, &base, &format!("{base}/cas/login"));

    let page = lost::fetch_page(
        &mut site,
        lost::LostScope::Missing(lost::LostStatus::Active),
        "",
        1,
        12,
    )
    .await
    .expect("重新登录后查询失物招领");
    assert_eq!(page.items.len(), 2);
    assert!(hust_cli_rs::auth::hkwxy::has_session_cookie(&jar, &base));
}

#[test]
fn lost_help_lists_subcommands_and_options() {
    let output = Command::cargo_bin("hust")
        .expect("hust 二进制")
        .args(["lost", "--help"])
        .output()
        .expect("运行 hust");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    for expected in [
        "missing",
        "found",
        "mine",
        "--keyword",
        "--page",
        "--status",
    ] {
        assert!(stdout.contains(expected), "missing {expected}: {stdout}");
    }
}
