use assert_cmd::Command;
use hust_cli_rs::auth::hubs;
use hust_cli_rs::common::semester::SemesterCode;
use hust_cli_rs::error::ErrorKind;
use hust_cli_rs::providers::hubs::schedule::{
    Weekday, fetch_current_semester_at, fetch_schedule_by_date_at, fetch_schedule_by_semester_at,
    fetch_schedule_by_week_at, fetch_week_info_at,
};
use hust_cli_rs::state::cookies::{CookieJar, StoredCookie};
use hust_cli_rs::state::http::HttpClient;
use jiff::civil::Date;
use tempfile::tempdir;
use wiremock::matchers::{header, header_regex, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

const CURRENT_SEMESTER_JSON: &str = r#"{
    "QMKSZC": 18,
    "XQMC": "2026年秋季",
    "QSRQ": "2026-08-31",
    "JSRQ": "2027-01-16",
    "XQH": "20261"
}"#;

const WEEK_INFO_JSON: &str = r#"{
    "SFFJ": "0",
    "ZZC": 20,
    "ZCFW": [
        {"KS": "2026-12-21", "JS": "2026-12-27", "ZC": 16}
    ],
    "DQXQ": {
        "QMKSZC": 18,
        "XQMC": "2026年秋季",
        "QSRQ": "2026-08-31",
        "JSRQ": "2027-01-16",
        "XQH": "20261"
    },
    "DQZC": "16"
}"#;

const COURSES_JSON: &str = r#"[
    {
        "JSJC": "2",
        "MXNJ": "2025",
        "ZC": 16,
        "KTBH": "TEST-CLASS-001",
        "KCMC": "理论力学（二）",
        "QSZC": 1,
        "XQH": "20261",
        "KCZXF": 3.0,
        "JSZC": 16,
        "JGXM": "王老师",
        "QZZC": "1-16周",
        "SKXS": "线下",
        "XQ": "1",
        "JC": "1-2",
        "KTMC": "理论力学教学班",
        "QSJC": "1",
        "KCBH": "TEST-001",
        "KCZXS": 48,
        "JSMC": "示例楼101",
        "BZ": ""
    }
]"#;

const SEMESTER_WEEKS_JSON: &str = r#"[
    {
        "ZC": 1,
        "KS": "2026-08-31",
        "JS": "2026-09-06",
        "MONDAY": [
            {"JC": "1-2", "KCMC": "高等数学", "JSMC": "示例楼101"}
        ],
        "TUESDAY": [],
        "WEDNESDAY": [],
        "THURSDAY": [],
        "FRIDAY": [],
        "SATURDAY": [],
        "SUNDAY": []
    }
]"#;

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
                .set_body_string("<html>landing</html>"),
        )
        .mount(server)
        .await;
}

fn insert_cookie(jar: &mut CookieJar, base_url: &str, name: &str, value: &str) {
    let domain = url::Url::parse(base_url)
        .expect("解析 mock 地址")
        .host_str()
        .expect("存在主机名")
        .to_owned();
    jar.insert_cookie(StoredCookie {
        domain,
        path: "/".to_owned(),
        name: name.to_owned(),
        value: value.to_owned(),
        secure: false,
        http_only: false,
        expired_at: None,
    });
}

fn hust(home: &std::path::Path) -> Command {
    let mut cmd = Command::cargo_bin("hust").expect("hust 二进制");
    cmd.env("HUST_CLI_HOME", home)
        .env_remove("HUST_CLI_CREDENTIAL_STORE");
    cmd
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
        .respond_with(ResponseTemplate::new(200).set_body_string(CURRENT_SEMESTER_JSON))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/schedule/selectZzc"))
        .and(query_param("dateTime", "2026-12-21"))
        .and(header("x-xsrf-token", "xsrf-1"))
        .respond_with(ResponseTemplate::new(200).set_body_string(WEEK_INFO_JSON))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/schedule/getStudentScheduleByDate"))
        .and(query_param("DATE", "2026-12-21"))
        .and(header("x-xsrf-token", "xsrf-1"))
        .respond_with(ResponseTemplate::new(200).set_body_string(COURSES_JSON))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/schedule/getStudentScheduleByzc"))
        .and(query_param("XQH", "20261"))
        .and(query_param("ZC", "16"))
        .and(header("x-xsrf-token", "xsrf-1"))
        .respond_with(ResponseTemplate::new(200).set_body_string(COURSES_JSON))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/schedule/getStudentScheduleByXqh"))
        .and(query_param("XQH", "20261"))
        .and(header("x-xsrf-token", "xsrf-1"))
        .respond_with(ResponseTemplate::new(200).set_body_string(SEMESTER_WEEKS_JSON))
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    let day = date(2026, 12, 21);

    let semester = fetch_current_semester_at(&client, &mut jar, &base)
        .await
        .expect("查询当前学期");
    assert_eq!(semester.code.as_str(), "20261");
    assert_eq!(semester.name, "2026年秋季");

    let week_info = fetch_week_info_at(&client, &mut jar, &base, day)
        .await
        .expect("查询周信息");
    assert!(!week_info.is_holiday);
    assert_eq!(week_info.current_week, 16);
    assert_eq!(week_info.total_weeks, 20);
    assert_eq!(week_info.current_semester.code.as_str(), "20261");

    let daily = fetch_schedule_by_date_at(&client, &mut jar, &base, day)
        .await
        .expect("查询日课表");
    assert_eq!(daily.len(), 1);
    assert_eq!(daily[0].course_name, "理论力学（二）");
    assert_eq!(daily[0].weekday, Weekday::Monday);
    assert_eq!(daily[0].teacher.as_deref(), Some("王老师"));

    let code: SemesterCode = "20261".parse().expect("构造学期代码");
    let weekly = fetch_schedule_by_week_at(&client, &mut jar, &base, &code, 16)
        .await
        .expect("查询周课表");
    assert_eq!(weekly.len(), 1);

    let weekly = fetch_schedule_by_semester_at(&client, &mut jar, &base, &code)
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
        .respond_with(ResponseTemplate::new(200).set_body_string("<html>login</html>"))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/schedule/getCurrentXq"))
        .and(header_regex("cookie", "JSESSIONID=session-new"))
        .and(header("x-xsrf-token", "xsrf-new"))
        .respond_with(ResponseTemplate::new(200).set_body_string(CURRENT_SEMESTER_JSON))
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    insert_cookie(&mut jar, &base, hubs::HUBS_SESSION_COOKIE, "session-old");
    insert_cookie(&mut jar, &base, hubs::HUBS_XSRF_COOKIE, "xsrf-old");

    let semester = fetch_current_semester_at(&client, &mut jar, &base)
        .await
        .expect("重新登录后查询学期");
    assert_eq!(semester.code.as_str(), "20261");
    assert!(jar.cookies.iter().any(|cookie| {
        cookie.name == hubs::HUBS_SESSION_COOKIE && cookie.value == "session-new"
    }));
}

#[tokio::test]
async fn login_failure_returns_auth_required() {
    let server = MockServer::start().await;
    let base = server.uri();
    Mock::given(method("GET"))
        .and(path("/cas/login"))
        .respond_with(ResponseTemplate::new(200).set_body_string("<html>login form</html>"))
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    let err = fetch_current_semester_at(&client, &mut jar, &base)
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
        .respond_with(ResponseTemplate::new(200).set_body_string("<html>login</html>"))
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    insert_cookie(&mut jar, &base, hubs::HUBS_SESSION_COOKIE, "session-old");
    let err = fetch_current_semester_at(&client, &mut jar, &base)
        .await
        .expect_err("应当失败");

    assert_eq!(err.kind(), ErrorKind::AuthRequired);
}

#[tokio::test]
async fn schedule_without_session_is_auth_required() {
    let home = tempdir().expect("创建临时目录");
    for args in [
        vec!["schedule"],
        vec!["schedule", "today", "--date", "2026-12-21"],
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
    let home = tempdir().expect("创建临时目录");
    let output = hust(home.path())
        .args(["schedule", "--help"])
        .output()
        .expect("运行 hust");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    for expected in ["today", "week", "semester", "--semester", "--date"] {
        assert!(stdout.contains(expected), "缺少 {expected}：{stdout}");
    }
}

#[test]
fn schedule_rejects_invalid_date_and_week() {
    let home = tempdir().expect("创建临时目录");
    let output = hust(home.path())
        .args(["schedule", "--date", "2026/12/21"])
        .output()
        .expect("运行 hust");
    assert_eq!(output.status.code(), Some(2));

    let output = hust(home.path())
        .args(["schedule", "week", "--week", "0"])
        .output()
        .expect("运行 hust");
    assert_eq!(output.status.code(), Some(2));
}
