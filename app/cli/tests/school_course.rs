use common::app_paths::test_home;
use common::cli::hust;
use hust_cli_rs::auth::mhub as mhub_auth;
use hust_cli_rs::error::ErrorKind;
use hust_cli_rs::providers::mhub::{self, school_course};
use hust_cli_rs::state::cookies::CookieJar;
use hust_cli_rs::state::http::HttpClient;
use wiremock::matchers::{header, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

mod common;

use common::fixtures::fixture;
use common::sites::mount_mhub_login;

#[tokio::test]
async fn queries_school_courses_by_keyword() {
    let server = MockServer::start().await;
    let base = server.uri();
    mount_mhub_login(&server, "/ksapController/urlUserKs", "session-1").await;

    Mock::given(method("GET"))
        .and(path("/wyckController/queryCourseList"))
        .and(query_param("kcmc", "C++"))
        .and(header("cookie", "JSESSIONID=session-1"))
        .and(header(
            "referer",
            format!("{base}/ksapController/urlUserKs").as_str(),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_string(fixture("mhub/course_list.json")))
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    let cas_login_url = format!("{base}/cas/login");
    let mut site = mhub::site_with(&client, &mut jar, &base, &cas_login_url);

    let courses = school_course::query_courses(&mut site, "C++")
        .await
        .expect("查询全校课程");
    drop(site);
    assert_eq!(courses.len(), 2);
    let first = &courses[0];
    assert_eq!(first.name, "C++程序设计（本）");
    assert_eq!(first.code, "DEMO001");
    assert_eq!(first.class_name, "示例课堂1：张三");
    assert_eq!(first.schedules.len(), 3);
    let slot = &first.schedules[0];
    assert_eq!(slot.teacher.as_deref(), Some("张三"));
    assert_eq!(slot.weekday.as_deref(), Some("星期三"));
    assert_eq!(slot.classroom.as_deref(), Some("示例楼A101"));
    assert_eq!(slot.start_week, Some(3));
    assert_eq!(slot.end_week, Some(12));
    assert_eq!(slot.start_period, Some(7));
    assert_eq!(slot.end_period, Some(8));
    assert!(mhub_auth::has_session_cookie(&jar, &base));
}

#[tokio::test]
async fn relogs_in_when_course_api_returns_login_html() {
    let server = MockServer::start().await;
    let base = server.uri();
    mount_mhub_login(&server, "/ksapController/urlUserKs", "session-new").await;

    Mock::given(method("GET"))
        .and(path("/wyckController/queryCourseList"))
        .and(header("cookie", "JSESSIONID=session-old"))
        .respond_with(
            ResponseTemplate::new(200).set_body_string(fixture("common/login_redirect.html")),
        )
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/wyckController/queryCourseList"))
        .and(header("cookie", "JSESSIONID=session-new"))
        .respond_with(ResponseTemplate::new(200).set_body_string(fixture("mhub/course_list.json")))
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    common::cookies::insert_cookie(
        &mut jar,
        &base,
        "/",
        mhub_auth::MHUB_SESSION_COOKIE,
        "session-old",
    );
    let mut site = mhub::site_with(&client, &mut jar, &base, &format!("{base}/cas/login"));

    let courses = school_course::query_courses(&mut site, "C++")
        .await
        .expect("重新登录后查询全校课程");
    drop(site);
    assert_eq!(courses.len(), 2);
    assert!(mhub_auth::has_session_cookie(&jar, &base));
}

#[tokio::test]
async fn school_course_login_failure_returns_auth_required() {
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
    let err = school_course::query_courses(&mut site, "C++")
        .await
        .expect_err("应当失败");
    assert_eq!(err.kind(), ErrorKind::AuthRequired);
}

#[test]
fn course_search_without_session_is_auth_required() {
    let home = test_home();
    let output = hust(home.path())
        .args(["course", "search", "C++"])
        .output()
        .expect("运行 hust");

    assert_eq!(output.status.code(), Some(3));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("错误：未登录"), "stderr: {stderr}");
}

#[test]
fn course_help_lists_search_subcommand() {
    let home = test_home();
    let output = hust(home.path())
        .args(["course", "--help"])
        .output()
        .expect("运行 hust");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("search"), "stdout: {stdout}");
    assert!(stdout.contains("全校课程"), "stdout: {stdout}");
}

#[test]
fn course_search_rejects_empty_keyword() {
    let home = test_home();
    let output = hust(home.path())
        .args(["course", "search", " "])
        .output()
        .expect("运行 hust");

    assert_eq!(output.status.code(), Some(2));
}
