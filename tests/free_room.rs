use assert_cmd::Command;
use common::app_paths::test_home;
use hust_cli_rs::auth::mhub as mhub_auth;
use hust_cli_rs::error::ErrorKind;
use hust_cli_rs::providers::mhub::{self, free_room};
use hust_cli_rs::state::cookies::{CookieJar, StoredCookie};
use hust_cli_rs::state::http::HttpClient;
use jiff::civil::Date;
use wiremock::matchers::{header, header_regex, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

mod common;

use common::fixtures::fixture;

async fn mount_mhub_login(server: &MockServer, session_cookie: &str) {
    let base = server.uri();
    Mock::given(method("GET"))
        .and(path("/cas/login"))
        .respond_with(ResponseTemplate::new(302).insert_header(
            "Location",
            format!("{base}/cas/landing?redirectUrl=/kxjsController/urlUserKxjs"),
        ))
        .mount(server)
        .await;
    Mock::given(method("GET"))
        .and(path("/cas/landing"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header(
                    "Set-Cookie",
                    format!("JSESSIONID={session_cookie}; Path=/; HttpOnly"),
                )
                .set_body_string(fixture("common/landing.html")),
        )
        .mount(server)
        .await;
}

fn insert_session_cookie(jar: &mut CookieJar, mhub_base_url: &str, value: &str) {
    let domain = url::Url::parse(mhub_base_url)
        .expect("解析 mock 地址")
        .host_str()
        .expect("存在主机名")
        .to_owned();
    jar.insert_cookie(StoredCookie {
        domain,
        path: "/".to_owned(),
        name: mhub_auth::MHUB_SESSION_COOKIE.to_owned(),
        value: value.to_owned(),
        secure: false,
        http_only: true,
        expired_at: None,
    });
}

fn hust(home: &std::path::Path) -> Command {
    let mut cmd = Command::cargo_bin("hust").expect("hust 二进制");
    cmd.env("HUST_CLI_HOME", home);
    cmd
}

#[tokio::test]
async fn lists_buildings_and_queries_free_rooms() {
    let server = MockServer::start().await;
    let base = server.uri();
    mount_mhub_login(&server, "session-1").await;

    Mock::given(method("GET"))
        .and(path("/CommonController/jslOpthions"))
        .and(header_regex("cookie", "JSESSIONID=session-1"))
        .and(header(
            "referer",
            format!("{base}/ksapController/urlUserKs").as_str(),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_string(fixture("mhub/buildings.json")))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/kxjsController/selectFreeRoom"))
        .and(query_param("sj", "2026-12-27"))
        .and(query_param("jxlbh", "D091"))
        .and(query_param("qsjcp", "1"))
        .and(query_param("jsjcp", "2"))
        .and(header("x-requested-with", "XMLHttpRequest"))
        .and(header_regex("cookie", "JSESSIONID=session-1"))
        .respond_with(ResponseTemplate::new(200).set_body_string(fixture("mhub/free_rooms.json")))
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    let cas_login_url = format!("{base}/cas/login");
    let mut site = mhub::site_with(&client, &mut jar, &base, &cas_login_url);

    let buildings = free_room::fetch_buildings(&mut site)
        .await
        .expect("查询楼栋");
    assert_eq!(buildings.len(), 18);
    assert_eq!(buildings[0].code, "B201");
    assert_eq!(buildings[0].name, "南区公共教学科研中心（西楼）");
    assert_eq!(buildings[0].campus_name(), "军山校区");
    let d091 = buildings
        .iter()
        .find(|building| building.code == "D091")
        .expect("包含东九楼A");
    assert_eq!(d091.name, "东九楼A");
    assert_eq!(d091.campus_name(), "主校区");

    let rooms = free_room::fetch_free_rooms(
        &mut site,
        Date::new(2026, 12, 27).expect("构造日期"),
        "D091",
        1,
        2,
    )
    .await
    .expect("查询空闲教室");
    assert_eq!(rooms.len(), 44);
    let first = &rooms[0];
    assert_eq!(first.code, "D09102001");
    assert_eq!(first.name, "A201教室");
    assert_eq!(first.floor, Some(2));
    assert_eq!(first.capacity, Some(36));
}

#[tokio::test]
async fn relogs_in_when_free_room_api_returns_empty_response() {
    let server = MockServer::start().await;
    let base = server.uri();
    mount_mhub_login(&server, "session-new").await;

    Mock::given(method("GET"))
        .and(path("/kxjsController/selectFreeRoom"))
        .and(header_regex("cookie", "JSESSIONID=session-old"))
        .respond_with(ResponseTemplate::new(200).set_body_string(""))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/kxjsController/selectFreeRoom"))
        .and(header_regex("cookie", "JSESSIONID=session-new"))
        .respond_with(ResponseTemplate::new(200).set_body_string(fixture("mhub/free_rooms.json")))
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    insert_session_cookie(&mut jar, &base, "session-old");
    let mut site = mhub::site_with(&client, &mut jar, &base, &format!("{base}/cas/login"));

    let rooms = free_room::fetch_free_rooms(
        &mut site,
        Date::new(2026, 12, 27).expect("构造日期"),
        "D091",
        1,
        2,
    )
    .await
    .expect("重新登录后查询空闲教室");
    drop(site);
    assert_eq!(rooms.len(), 44);
    assert!(jar.cookies.iter().any(|cookie| {
        cookie.name == mhub_auth::MHUB_SESSION_COOKIE && cookie.value == "session-new"
    }));
}

#[tokio::test]
async fn free_room_login_failure_returns_auth_required() {
    let server = MockServer::start().await;
    let base = server.uri();
    Mock::given(method("GET"))
        .and(path("/cas/login"))
        .respond_with(ResponseTemplate::new(200).set_body_string(fixture("common/login_form.html")))
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    let mut site = mhub::site_with(&client, &mut jar, &base, &format!("{base}/cas/login"));
    let err = free_room::fetch_free_rooms(
        &mut site,
        Date::new(2026, 12, 27).expect("构造日期"),
        "D091",
        1,
        2,
    )
    .await
    .expect_err("应当失败");
    assert_eq!(err.kind(), ErrorKind::AuthRequired);
}

#[test]
fn free_room_without_session_is_auth_required() {
    let home = test_home();
    for args in [
        vec!["free-room", "buildings"],
        vec!["free-room", "--building", "D091"],
    ] {
        let output = hust(home.path()).args(&args).output().expect("运行 hust");
        assert_eq!(output.status.code(), Some(3), "args: {args:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("错误：未登录"), "stderr: {stderr}");
    }
}

#[test]
fn free_room_help_lists_options_and_buildings() {
    let home = test_home();
    let output = hust(home.path())
        .args(["free-room", "--help"])
        .output()
        .expect("运行 hust");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("buildings"), "stdout: {stdout}");
    assert!(stdout.contains("--building"), "stdout: {stdout}");
    assert!(stdout.contains("--date"), "stdout: {stdout}");
    assert!(stdout.contains("--start"), "stdout: {stdout}");
    assert!(stdout.contains("--end"), "stdout: {stdout}");
}

#[test]
fn free_room_rejects_invalid_period_bounds() {
    let home = test_home();
    let output = hust(home.path())
        .args(["free-room", "--building", "D091", "--start", "12"])
        .output()
        .expect("运行 hust");
    assert_eq!(output.status.code(), Some(2));

    let output = hust(home.path())
        .args(["free-room", "--building", "D091", "--end", "1"])
        .output()
        .expect("运行 hust");
    assert_eq!(output.status.code(), Some(2));
}
