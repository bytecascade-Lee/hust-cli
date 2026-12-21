use assert_cmd::Command;
use hust_cli_rs::auth::mhub;
use hust_cli_rs::common::semester::SemesterCode;
use hust_cli_rs::error::ErrorKind;
use hust_cli_rs::providers::mhub::exam::{
    ExamType, fetch_current_semester_at, fetch_semesters_at, query_exams_at,
};
use hust_cli_rs::state::cookies::{CookieJar, StoredCookie};
use hust_cli_rs::state::http::HttpClient;
use tempfile::tempdir;
use wiremock::matchers::{body_json, header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const CURRENT_SEMESTER_JSON: &str = r#"{
    "xqOptions": {
        "QMKSZC": 18,
        "XQMC": "2025-2026学年第2学期",
        "QSRQ": "2026-02-17",
        "JSRQ": "2026-06-28",
        "BZXQMC": "2025-2026-2",
        "XQH": "20252"
    }
}"#;

const EXAM_LIST_JSON: &str = r#"{
    "endRow": 1,
    "hasNextPage": false,
    "list": [
        {
            "KSRQ": "2026-05-30 AM",
            "SCHEDULEID": "1001",
            "XQMC": "2025-2026学年第2学期",
            "SFID": "U000000001",
            "DWMC": "示例学院",
            "PKBH": "1",
            "KTBH": "01",
            "KCMC": "高等数学",
            "XQH": "20252",
            "XM": "张三",
            "KSLX": "1",
            "KCBH": "MATH101",
            "JSMC": "示例楼101",
            "ZHSKZC": 12
        }
    ],
    "pageNum": 1,
    "pageSize": 100,
    "pages": 1,
    "size": 1,
    "total": 1
}"#;

const SEMESTER_LIST_JSON: &str = r#"[
    {
        "XQMC": "2025-2026学年第2学期",
        "QSRQ": "2026-02-17",
        "JDXQMC": "25-26-2",
        "JSRQ": "2026-06-28",
        "XQH": "20252"
    },
    {
        "XQMC": "2025-2026学年第1学期",
        "QSRQ": "2025-09-01",
        "JDXQMC": "25-26-1",
        "JSRQ": "2026-01-16",
        "XQH": "20251"
    }
]"#;

async fn mount_mhub_login(server: &MockServer, session_cookie: &str) {
    let base = server.uri();
    Mock::given(method("GET"))
        .and(path("/cas/login"))
        .respond_with(ResponseTemplate::new(302).insert_header(
            "Location",
            format!("{base}/cas/landing?redirectUrl=/ksapController/urlUserKs"),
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
                .set_body_string("<html>landing</html>"),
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
        name: mhub::MHUB_SESSION_COOKIE.to_owned(),
        value: value.to_owned(),
        secure: false,
        http_only: true,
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
async fn logs_in_and_queries_current_semester_and_exams() {
    let server = MockServer::start().await;
    let base = server.uri();
    mount_mhub_login(&server, "session-1").await;

    Mock::given(method("GET"))
        .and(path("/CommonController/xqOpthions"))
        .and(header("cookie", "JSESSIONID=session-1"))
        .respond_with(ResponseTemplate::new(200).set_body_string(CURRENT_SEMESTER_JSON))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/ksapController/getStuKsxx"))
        .and(header("cookie", "JSESSIONID=session-1"))
        .and(header("content-type", "application/json;charset=UTF-8"))
        .and(header(
            "referer",
            format!("{base}/ksapController/urlUserKs").as_str(),
        ))
        .and(body_json(serde_json::json!({
            "pageIndex": 1,
            "pageSize": 100,
            "kslx": "1",
            "kcmc": "高等数学",
            "xqh": "20252"
        })))
        .respond_with(ResponseTemplate::new(200).set_body_string(EXAM_LIST_JSON))
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    let cas_login_url = format!("{base}/cas/login");

    let semester = fetch_current_semester_at(&client, &mut jar, &base, &cas_login_url)
        .await
        .expect("查询当前学期");
    assert_eq!(semester.code.as_str(), "20252");
    assert_eq!(semester.name, "2025-2026学年第2学期");
    assert_eq!(semester.start_date.to_string(), "2026-02-17");
    assert_eq!(semester.end_date.to_string(), "2026-06-28");

    let code: SemesterCode = semester.code.clone();
    let exams = query_exams_at(
        &client,
        &mut jar,
        &base,
        &cas_login_url,
        &code,
        Some("高等数学"),
        ExamType::Normal,
    )
    .await
    .expect("查询考试");
    assert_eq!(exams.len(), 1);
    assert_eq!(exams[0].course_name, "高等数学");
    assert_eq!(exams[0].exam_date.to_string(), "2026-05-30 上午");
    assert_eq!(exams[0].classroom.as_deref(), Some("示例楼101"));
    assert_eq!(exams[0].exam_type, ExamType::Normal);
}

#[tokio::test]
async fn relogs_in_when_api_returns_login_html() {
    let server = MockServer::start().await;
    let base = server.uri();
    mount_mhub_login(&server, "session-new").await;

    Mock::given(method("GET"))
        .and(path("/CommonController/getXqList"))
        .and(header("cookie", "JSESSIONID=session-old"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_string("<html><script>location.href='/cas/login'</script></html>"),
        )
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/CommonController/getXqList"))
        .and(header("cookie", "JSESSIONID=session-new"))
        .respond_with(ResponseTemplate::new(200).set_body_string(SEMESTER_LIST_JSON))
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    insert_session_cookie(&mut jar, &base, "session-old");
    let cas_login_url = format!("{base}/cas/login");

    let semesters = fetch_semesters_at(&client, &mut jar, &base, &cas_login_url)
        .await
        .expect("重新登录后查询学期");
    assert_eq!(semesters.len(), 2);
    assert_eq!(semesters[0].code.as_str(), "20252");
    assert!(jar
        .cookies
        .iter()
        .any(|cookie| cookie.name == mhub::MHUB_SESSION_COOKIE && cookie.value == "session-new"));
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
    let err = fetch_semesters_at(&client, &mut jar, &base, &format!("{base}/cas/login"))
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
    mount_mhub_login(&server, "session-new").await;

    Mock::given(method("GET"))
        .and(path("/CommonController/getXqList"))
        .respond_with(ResponseTemplate::new(200).set_body_string("<html>login</html>"))
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    insert_session_cookie(&mut jar, &base, "session-old");
    let err = fetch_semesters_at(&client, &mut jar, &base, &format!("{base}/cas/login"))
        .await
        .expect_err("应当失败");

    assert_eq!(err.kind(), ErrorKind::AuthRequired);
}

#[tokio::test]
async fn exam_without_session_is_auth_required() {
    let home = tempdir().expect("创建临时目录");
    let output = hust(home.path())
        .args(["exam"])
        .output()
        .expect("运行 hust");

    assert_eq!(output.status.code(), Some(3));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("错误：未登录"), "stderr: {stderr}");
}

#[test]
fn exam_help_lists_subcommand_and_filters() {
    let home = tempdir().expect("创建临时目录");
    let output = hust(home.path())
        .args(["exam", "--help"])
        .output()
        .expect("运行 hust");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("list"), "stdout: {stdout}");
    assert!(stdout.contains("--semester"), "stdout: {stdout}");
    assert!(stdout.contains("--course"), "stdout: {stdout}");
    assert!(stdout.contains("--type"), "stdout: {stdout}");
    assert!(stdout.contains("normal"), "stdout: {stdout}");
    assert!(stdout.contains("makeup"), "stdout: {stdout}");
}

#[test]
fn exam_rejects_invalid_type_and_empty_semester() {
    let home = tempdir().expect("创建临时目录");
    let output = hust(home.path())
        .args(["exam", "--type", "invalid"])
        .output()
        .expect("运行 hust");
    assert_eq!(output.status.code(), Some(2));

    let output = hust(home.path())
        .args(["exam", "--semester", " "])
        .output()
        .expect("运行 hust");
    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn exam_list_command_is_registered() {
    let home = tempdir().expect("创建临时目录");
    let output = hust(home.path())
        .args(["exam", "list"])
        .output()
        .expect("运行 hust");
    assert_eq!(output.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("错误：未登录"), "stderr: {stderr}");
}
