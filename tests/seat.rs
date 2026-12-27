use assert_cmd::Command;
use hust_cli_rs::error::ErrorKind;
use hust_cli_rs::providers::inqseat::{self, ClassroomStatus};
use hust_cli_rs::state::cookies::CookieJar;
use hust_cli_rs::state::http::HttpClient;
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

mod common;

use common::fixtures::fixture;

#[tokio::test]
async fn fetches_campuses_buildings_and_building_state_without_auth() {
    let server = MockServer::start().await;
    let base = server.uri();

    Mock::given(method("GET"))
        .and(path("/student-api/v1/mobile/campus"))
        .respond_with(ResponseTemplate::new(200).set_body_string(fixture("inqseat/campuses.json")))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/student-api/v1/mobile/home"))
        .and(query_param("campus", "主校区"))
        .respond_with(ResponseTemplate::new(200).set_body_string(fixture("inqseat/home_main.json")))
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/student-api/v1/mobile/building/state"))
        .and(query_param("name", "东九楼A"))
        .respond_with(
            ResponseTemplate::new(200).set_body_string(fixture("inqseat/building_state.json")),
        )
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    let mut site = inqseat::site_with(&client, &mut jar, &base);

    let campuses = inqseat::fetch_campuses(&mut site).await.expect("查询校区");
    assert_eq!(campuses, vec!["主校区", "同济校区", "军山校区"]);

    let buildings = inqseat::fetch_buildings(&mut site, "主校区")
        .await
        .expect("查询教学楼");
    assert_eq!(buildings.len(), 2);
    assert_eq!(buildings[0].name, "西十二楼N");
    assert_eq!(buildings[0].exist, 110);
    assert_eq!(buildings[0].contain, 8702);
    assert_eq!(buildings[0].free_seats(), Some(8592));
    assert_eq!(buildings[1].name, "东九楼A");
    assert_eq!(buildings[1].free_seats(), Some(1734));

    let state = inqseat::fetch_building_state(&mut site, "东九楼A")
        .await
        .expect("查询教学楼座位");
    assert_eq!(state.now_lesson, 10.0);
    assert_eq!(state.classrooms.len(), 3);

    let first = &state.classrooms[0];
    assert_eq!(first.class_name, "109");
    assert_eq!(first.floor, "1");
    assert_eq!(first.contain, 36);
    assert_eq!(first.exist, 3);
    assert_eq!(
        first.current_status(state.now_lesson),
        ClassroomStatus::Free
    );
    assert_eq!(first.free_seats(state.now_lesson), Some(33));

    let in_class = &state.classrooms[1];
    assert_eq!(in_class.class_name, "101");
    assert_eq!(in_class.exist, -1);
    assert_eq!(
        in_class.current_status(state.now_lesson),
        ClassroomStatus::InClass
    );
    assert_eq!(in_class.free_seats(state.now_lesson), None);
}

#[tokio::test]
async fn maps_non_zero_business_code_to_upstream_error() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/student-api/v1/mobile/campus"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_string(r#"{"code":500,"msg":"服务异常","data":null}"#),
        )
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    let mut site = inqseat::site_with(&client, &mut jar, &server.uri());
    let err = inqseat::fetch_campuses(&mut site)
        .await
        .expect_err("应当返回业务错误");
    assert_eq!(err.kind(), ErrorKind::Upstream);
    assert!(err.message().contains("500"), "{err}");
    assert!(err.message().contains("服务异常"), "{err}");
}

#[tokio::test]
async fn maps_http_error_to_upstream_error() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/student-api/v1/mobile/campus"))
        .respond_with(ResponseTemplate::new(502))
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    let mut site = inqseat::site_with(&client, &mut jar, &server.uri());
    let err = inqseat::fetch_campuses(&mut site)
        .await
        .expect_err("应当返回 HTTP 错误");
    assert_eq!(err.kind(), ErrorKind::Upstream);
    assert!(err.message().contains("502"), "{err}");
}

#[test]
fn seat_help_lists_options_and_campuses() {
    let output = Command::cargo_bin("hust")
        .expect("hust 二进制")
        .args(["seat", "--help"])
        .output()
        .expect("运行 hust");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("campuses"), "stdout: {stdout}");
    assert!(stdout.contains("--campus"), "stdout: {stdout}");
    assert!(stdout.contains("--building"), "stdout: {stdout}");
}

#[test]
fn seat_rejects_conflicting_campus_and_building() {
    let output = Command::cargo_bin("hust")
        .expect("hust 二进制")
        .args(["seat", "--campus", "主校区", "--building", "东九楼A"])
        .output()
        .expect("运行 hust");
    assert_eq!(output.status.code(), Some(2));
}
