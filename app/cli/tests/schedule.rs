use common::app_paths::test_home;
use common::cli::hust;
use hust_cli_rs::auth::hubs as hubs_auth;
use hust_cli_rs::common::semester::SemesterCode;
use hust_cli_rs::error::ErrorKind;
use hust_cli_rs::providers::hubs;
use hust_cli_rs::providers::hubs::schedule::{self, Weekday};
use hust_cli_rs::state::cookies::CookieJar;
use hust_cli_rs::state::http::HttpClient;
use jiff::civil::Date;
use wiremock::matchers::{header, header_regex, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

mod common;

use common::cookies::insert_cookie;
use common::fixtures::fixture;

fn date(year: i16, month: i8, day: i8) -> Date {
    Date::new(year, month, day).expect("构造日期")
}

async fn mount_hubs_login(server: &MockServer, session_cookie: &str, xsrf_token: &str) {
    let base = server.uri();
    Mock::given(method("GET"))
        .and(path("/cas/login"))
        .respond_with(ResponseTemplate::new(302).insert_header(
            "Location",
            format!("{base}/cas/session?redirectUrl=/basicInformation"),
        ))
        .mount(server)
        .await;
    Mock::given(method("GET"))
        .and(path("/cas/session"))
        .respond_with(
            ResponseTemplate::new(302)
                .insert_header("Location", format!("{base}/cas/xsrf"))
                .insert_header(
                    "Set-Cookie",
                    format!("JSESSIONID={session_cookie}; Path=/; HttpOnly"),
                ),
        )
        .mount(server)
        .await;
    Mock::given(method("GET"))
        .and(path("/cas/xsrf"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("Set-Cookie", format!("XSRF-TOKEN={xsrf_token}; Path=/"))
                .set_body_string(fixture("common/landing.html")),
        )
        .mount(server)
        .await;
}

#[tokio::test]
async fn logs_in_and_queries_all_schedule_endpoints() {
    let server = MockServer::start().await;
    let base = server.uri();
    mount_hubs_login(&server, "session-1", "xsrf-1").await;

    Mock::given(method("GET"))
        .and(path("/schedule/getCurrentXq"))
        .and(header_regex("cookie", "JSESSIONID=session-1"))
        .and(header("x-xsrf-token", "xsrf-1"))
        .respond_with(
            ResponseTemplate::new(200).set_body_string(fixture("hubs/current_semester.json")),
        )
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/schedule/selectZzc"))
        .and(query_param("dateTime", "2001-12-21"))
        .and(header("x-xsrf-token", "xsrf-1"))
        .respond_with(ResponseTemplate::new(200).set_body_string(fixture("hubs/week_info.json")))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/schedule/getStudentScheduleByDate"))
        .and(query_param("DATE", "2001-12-21"))
        .and(header("x-xsrf-token", "xsrf-1"))
        .respond_with(ResponseTemplate::new(200).set_body_string(fixture("hubs/courses.json")))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/schedule/getStudentScheduleByzc"))
        .and(query_param("XQH", "20011"))
        .and(query_param("ZC", "16"))
        .and(header("x-xsrf-token", "xsrf-1"))
        .respond_with(ResponseTemplate::new(200).set_body_string(fixture("hubs/courses.json")))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/schedule/getStudentScheduleByXqh"))
        .and(query_param("XQH", "20011"))
        .and(header("x-xsrf-token", "xsrf-1"))
        .respond_with(
            ResponseTemplate::new(200).set_body_string(fixture("hubs/semester_weeks.json")),
        )
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    let day = date(2001, 12, 21);
    let mut site = hubs::site_with(&client, &mut jar, &base);

    let semester = schedule::fetch_current_semester(&mut site)
        .await
        .expect("查询当前学期");
    assert_eq!(semester.code.as_str(), "20011");
    assert_eq!(semester.name, "2001年秋季");

    let week_info = schedule::fetch_week_info(&mut site, day)
        .await
        .expect("查询周信息");
    assert!(!week_info.is_holiday);
    assert_eq!(week_info.current_week, 16);
    assert_eq!(week_info.total_weeks, 20);
    assert_eq!(week_info.current_semester.code.as_str(), "20011");

    let daily = schedule::fetch_schedule_by_date(&mut site, day)
        .await
        .expect("查询日课表");
    assert_eq!(daily.len(), 1);
    assert_eq!(daily[0].course_name, "理论力学（二）");
    assert_eq!(daily[0].weekday, Weekday::Monday);
    assert_eq!(daily[0].teacher.as_deref(), Some("王老师"));

    let code: SemesterCode = "20011".parse().expect("构造学期代码");
    let weekly = schedule::fetch_schedule_by_week(&mut site, &code, 16)
        .await
        .expect("查询周课表");
    assert_eq!(weekly.len(), 1);

    let weekly = schedule::fetch_schedule_by_semester(&mut site, &code)
        .await
        .expect("查询学期课表");
    assert_eq!(weekly.len(), 1);
    assert_eq!(weekly[0].week, 1);
    assert_eq!(weekly[0].days()[0].0, Weekday::Monday);
    assert_eq!(weekly[0].days()[0].1.len(), 1);
}

#[tokio::test]
async fn relogs_in_when_api_returns_login_html() {
    let server = MockServer::start().await;
    let base = server.uri();
    mount_hubs_login(&server, "session-new", "xsrf-new").await;

    Mock::given(method("GET"))
        .and(path("/schedule/getCurrentXq"))
        .and(header_regex("cookie", "JSESSIONID=session-old"))
        .respond_with(ResponseTemplate::new(200).set_body_string(fixture("common/login.html")))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/schedule/getCurrentXq"))
        .and(header_regex("cookie", "JSESSIONID=session-new"))
        .and(header("x-xsrf-token", "xsrf-new"))
        .respond_with(
            ResponseTemplate::new(200).set_body_string(fixture("hubs/current_semester.json")),
        )
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    insert_cookie(
        &mut jar,
        &base,
        "/",
        hubs_auth::HUBS_SESSION_COOKIE,
        "session-old",
    );
    insert_cookie(
        &mut jar,
        &base,
        "/",
        hubs_auth::HUBS_XSRF_COOKIE,
        "xsrf-old",
    );
    let mut site = hubs::site_with(&client, &mut jar, &base);

    let semester = schedule::fetch_current_semester(&mut site)
        .await
        .expect("重新登录后查询学期");
    drop(site);
    assert_eq!(semester.code.as_str(), "20011");
    assert!(jar.cookies.iter().any(|cookie| {
        cookie.name == hubs_auth::HUBS_SESSION_COOKIE && cookie.value == "session-new"
    }));
}

#[tokio::test]
async fn login_failure_returns_auth_required() {
    let server = MockServer::start().await;
    let base = server.uri();
    Mock::given(method("GET"))
        .and(path("/cas/login"))
        .respond_with(ResponseTemplate::new(200).set_body_string(fixture("common/login_form.html")))
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    let mut site = hubs::site_with(&client, &mut jar, &base);
    let err = schedule::fetch_current_semester(&mut site)
        .await
        .expect_err("应当失败");

    assert_eq!(err.kind(), ErrorKind::AuthRequired);
    assert!(
        err.message().contains("CAS 会话可能已失效"),
        "{}",
        err.message()
    );
}

#[tokio::test]
async fn retry_still_returning_login_html_is_auth_required() {
    let server = MockServer::start().await;
    let base = server.uri();
    mount_hubs_login(&server, "session-new", "xsrf-new").await;

    Mock::given(method("GET"))
        .and(path("/schedule/getCurrentXq"))
        .respond_with(ResponseTemplate::new(200).set_body_string(fixture("common/login.html")))
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    insert_cookie(
        &mut jar,
        &base,
        "/",
        hubs_auth::HUBS_SESSION_COOKIE,
        "session-old",
    );
    let mut site = hubs::site_with(&client, &mut jar, &base);
    let err = schedule::fetch_current_semester(&mut site)
        .await
        .expect_err("应当失败");

    assert_eq!(err.kind(), ErrorKind::AuthRequired);
}

#[tokio::test]
async fn schedule_without_session_is_auth_required() {
    let home = test_home();
    for args in [
        vec!["schedule"],
        vec!["schedule", "today", "--date", "2001-12-21"],
        vec!["schedule", "week", "--week", "16"],
        vec!["schedule", "semester"],
    ] {
        let output = hust(home.path()).args(&args).output().expect("运行 hust");
        assert_eq!(output.status.code(), Some(3), "args: {args:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("错误：未登录"), "stderr: {stderr}");
    }
}

#[test]
fn schedule_help_lists_subcommands_and_flags() {
    let home = test_home();
    let output = hust(home.path())
        .args(["schedule", "--help"])
        .output()
        .expect("运行 hust");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    for expected in ["today", "week", "semester"] {
        assert!(stdout.contains(expected), "缺少 {expected}：{stdout}");
    }

    for (subcommand, flags) in [
        ("today", &["--date"][..]),
        ("week", &["--semester", "--week"][..]),
        ("semester", &["--semester"][..]),
    ] {
        let output = hust(home.path())
            .args(["schedule", subcommand, "--help"])
            .output()
            .expect("运行 hust");
        assert!(output.status.success(), "子命令 {subcommand} 帮助失败");
        let stdout = String::from_utf8_lossy(&output.stdout);
        for flag in flags {
            assert!(stdout.contains(flag), "{subcommand} 缺少 {flag}：{stdout}");
        }
    }
}

#[test]
fn schedule_rejects_invalid_date_and_week() {
    let home = test_home();
    let output = hust(home.path())
        .args(["schedule", "today", "--date", "2001/12/21"])
        .output()
        .expect("运行 hust");
    assert_eq!(output.status.code(), Some(2));

    let output = hust(home.path())
        .args(["schedule", "week", "--week", "0"])
        .output()
        .expect("运行 hust");
    assert_eq!(output.status.code(), Some(2));
}
