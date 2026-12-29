use common::app_paths::test_home;
use common::cli::hust;
use hust_cli_rs::auth::dekt as dekt_auth;
use hust_cli_rs::error::ErrorKind;
use hust_cli_rs::providers::dekt;
use hust_cli_rs::state::cookies::CookieJar;
use hust_cli_rs::state::http::HttpClient;
use wiremock::matchers::{header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

mod common;

use common::cookies::insert_cookie;
use common::fixtures::fixture;

async fn mount_dekt_login(server: &MockServer, token: &str) {
    let base = server.uri();
    Mock::given(method("GET"))
        .and(path("/cas/login"))
        .respond_with(ResponseTemplate::new(302).insert_header(
            "Location",
            format!("{base}/2ke-backend/cas/login?ticket=ST-1"),
        ))
        .mount(server)
        .await;
    Mock::given(method("GET"))
        .and(path("/2ke-backend/cas/login"))
        .and(query_param("ticket", "ST-1"))
        .respond_with(
            ResponseTemplate::new(302)
                .insert_header("Location", format!("{base}/login?token={token}")),
        )
        .mount(server)
        .await;
}

#[tokio::test]
async fn fetches_transcript_after_cas_login() {
    let server = MockServer::start().await;
    let base = server.uri();
    mount_dekt_login(&server, "token-1").await;

    Mock::given(method("GET"))
        .and(path("/2ke-backend/student_activity/my_transcript"))
        .and(header("authorization", "token-1"))
        .respond_with(ResponseTemplate::new(200).set_body_string(fixture("dekt/transcript.json")))
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    let mut site = dekt::site_with(&client, &mut jar, &base, &format!("{base}/cas/login"));

    let transcript = dekt::fetch_transcript(&mut site)
        .await
        .expect("查询第二课堂成绩单");
    drop(site);
    assert_eq!(transcript.summary.study_hours, Some(12.5));
    assert_eq!(transcript.summary.volunteer_hours, Some(6.5));
    assert_eq!(transcript.activities.len(), 3);
    assert_eq!(transcript.activities[0].name, "示例活动甲（主题讲座）");
    assert_eq!(
        transcript.activities[0].category.as_deref(),
        Some("思想成长")
    );
    assert_eq!(
        transcript.activities[0].start_time.as_deref(),
        Some("2001-01-02 03:04")
    );
    assert_eq!(transcript.activities[0].study_hour, Some(4.0));
    assert_eq!(transcript.activities[0].volunteer_hours, None);
    assert_eq!(transcript.activities[2].name, "示例志愿活动丙（志愿服务）");
    assert_eq!(
        transcript.activities[2].category.as_deref(),
        Some("志愿公益")
    );
    assert_eq!(transcript.activities[2].volunteer_hours, Some(6.5));
    assert_eq!(
        dekt_auth::session_token(&jar, &base).as_deref(),
        Some("token-1")
    );
}

#[tokio::test]
async fn relogs_in_when_transcript_api_returns_401_business_code() {
    let server = MockServer::start().await;
    let base = server.uri();
    mount_dekt_login(&server, "token-new").await;

    Mock::given(method("GET"))
        .and(path("/2ke-backend/student_activity/my_transcript"))
        .and(header("authorization", "token-old"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_string(r#"{"code":401,"msg":"会话非法，请重新登录","timestamp":1}"#),
        )
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/2ke-backend/student_activity/my_transcript"))
        .and(header("authorization", "token-new"))
        .respond_with(ResponseTemplate::new(200).set_body_string(fixture("dekt/transcript.json")))
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    insert_cookie(
        &mut jar,
        &base,
        "/__hust_cli",
        dekt_auth::TOKEN_COOKIE,
        "token-old",
    );
    let mut site = dekt::site_with(&client, &mut jar, &base, &format!("{base}/cas/login"));

    let transcript = dekt::fetch_transcript(&mut site)
        .await
        .expect("重新登录后查询第二课堂成绩单");
    drop(site);
    assert_eq!(transcript.activities.len(), 3);
    assert_eq!(
        dekt_auth::session_token(&jar, &base).as_deref(),
        Some("token-new")
    );
}

#[tokio::test]
async fn dekt_login_failure_returns_auth_required() {
    let server = MockServer::start().await;
    let base = server.uri();
    Mock::given(method("GET"))
        .and(path("/cas/login"))
        .respond_with(ResponseTemplate::new(200).set_body_string(fixture("common/login_form.html")))
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    let mut site = dekt::site_with(&client, &mut jar, &base, &format!("{base}/cas/login"));
    let err = dekt::fetch_transcript(&mut site)
        .await
        .expect_err("应当失败");

    assert_eq!(err.kind(), ErrorKind::AuthRequired);
}

#[test]
fn volunteer_grade_without_session_is_auth_required() {
    let home = test_home();
    let output = hust(home.path())
        .args(["volunteer", "grade"])
        .output()
        .expect("运行 hust");

    assert_eq!(output.status.code(), Some(3));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("错误：未登录"), "stderr: {stderr}");
}

#[test]
fn volunteer_help_lists_grade_subcommand() {
    let home = test_home();
    let output = hust(home.path())
        .args(["volunteer", "--help"])
        .output()
        .expect("运行 hust");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("grade"), "stdout: {stdout}");
    assert!(stdout.contains("第二课堂成绩单"), "stdout: {stdout}");
}

#[test]
fn removed_transcript_and_dekt_commands_are_rejected() {
    let home = test_home();
    for command in ["transcript", "dekt"] {
        let output = hust(home.path())
            .args([command])
            .output()
            .expect("运行 hust");

        assert_eq!(output.status.code(), Some(2), "command: {command}");
    }
}
