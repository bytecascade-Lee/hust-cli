use assert_cmd::Command;
use hust_cli_rs::error::ErrorKind;
use hust_cli_rs::providers::mhub::grade::{
    SemesterTerm, query_all_grades_at, query_all_grades_with_courses_at, query_semester_grade_at,
    query_year_grade_at,
};
use hust_cli_rs::state::cookies::CookieJar;
use hust_cli_rs::state::http::HttpClient;
use std::str::FromStr;
use tempfile::tempdir;
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

const SEMESTER_HTML: &str = r#"
<html><body>
<table>
  <thead><tr><th>课程名称</th><th>学分</th><th>成绩</th><th>备注</th></tr></thead>
  <tbody>
    <tr class="tablelist1"><td>测试课程甲</td><td>2.5</td><td>90</td><td></td></tr>
    <tr class="tablelist1"><td>测试课程乙</td><td>2.5</td><td>80</td><td>缓考</td></tr>
    <tr><th class="tigbg">加权排名成绩</th><th colspan="3">85.00</th></tr>
    <tr><th class="tigbg">必修课总学分</th><th colspan="3">5.00</th></tr>
    <tr><th class="tigbg">公选课总学分</th><th colspan="3">0</th></tr>
    <tr><th class="tigbg">总学分</th><th colspan="3">5</th></tr>
  </tbody>
</table>
</body></html>
"#;

const SEMESTER_EMPTY_HTML: &str = r#"
<html><body>
<table>
  <thead><tr><th>课程名称</th><th>学分</th><th>成绩</th><th>备注</th></tr></thead>
  <tbody>
    <tr><th class="tigbg">加权排名成绩</th><th colspan="3">90.00</th></tr>
    <tr><th class="tigbg">必修课总学分</th><th colspan="3">5.00</th></tr>
  </tbody>
</table>
</body></html>
"#;

const ALL_GRADES_HTML: &str = r#"
<html><body>
<table>
  <thead><tr><th>学年</th><th>学期</th><th>学期加权</th><th>必修学分</th><th>学年加权</th></tr></thead>
  <tbody>
    <tr class="tablelist1">
      <td rowspan="2">2025 ～ 2026</td>
      <td>第一学期</td>
      <td>80.00</td>
      <td>5.00</td>
      <td rowspan="2">85.00</td>
    </tr>
    <tr class="tablelist1">
      <td>第二学期</td>
      <td>90.00</td>
      <td>5.00</td>
    </tr>
    <tr><td colspan="2">总加权成绩</td><td colspan="3">85.00</td></tr>
    <tr><td colspan="2">必修课总学分</td><td colspan="3">10.00</td></tr>
    <tr><td colspan="2">公选课总学分</td><td colspan="3">0</td></tr>
    <tr><td colspan="2">总学分</td><td colspan="3">10.00</td></tr>
  </tbody>
</table>
</body></html>
"#;

fn decimal(text: &str) -> rust_decimal::Decimal {
    rust_decimal::Decimal::from_str(text).expect("解析小数")
}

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
                .insert_header("Set-Cookie", format!("JSESSIONID={session_cookie}; Path=/"))
                .set_body_string("<html>landing</html>"),
        )
        .mount(server)
        .await;
}

fn hust(home: &std::path::Path) -> Command {
    let mut cmd = Command::cargo_bin("hust").expect("hust 二进制");
    cmd.env("HUST_CLI_HOME", home)
        .env_remove("HUST_CLI_CREDENTIAL_STORE");
    cmd
}

#[tokio::test]
async fn queries_semester_grade_html() {
    let server = MockServer::start().await;
    let base = server.uri();
    mount_mhub_login(&server, "session-1").await;
    Mock::given(method("GET"))
        .and(path("/CjcxController/fianCjInfo"))
        .and(query_param("xn", "2026"))
        .and(query_param("xq", "1"))
        .respond_with(ResponseTemplate::new(200).set_body_string(SEMESTER_HTML))
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    let grade = query_semester_grade_at(
        &client,
        &mut jar,
        &base,
        &format!("{base}/cas/login"),
        2026,
        SemesterTerm::First,
    )
    .await
    .expect("查询学期成绩");

    assert_eq!(grade.year.to_string(), "2026 ～ 2027");
    assert_eq!(grade.courses.len(), 2);
    assert_eq!(grade.courses[0].name, "测试课程甲");
    assert_eq!(grade.courses[0].gpa, Some(decimal("4.5")));
    assert_eq!(grade.courses[1].name, "测试课程乙");
    assert_eq!(grade.courses[1].remark.as_deref(), Some("缓考"));
    assert_eq!(grade.weighted_avg, Some(decimal("85.00")));
    assert_eq!(grade.required_credits, Some(decimal("5.00")));
    assert_eq!(grade.gpa, decimal("4.00"));
}

#[tokio::test]
async fn queries_year_grade_across_both_terms() {
    let server = MockServer::start().await;
    let base = server.uri();
    mount_mhub_login(&server, "session-1").await;

    Mock::given(method("GET"))
        .and(path("/CjcxController/fianCjInfo"))
        .and(query_param("xn", "2025"))
        .and(query_param("xq", "1"))
        .respond_with(ResponseTemplate::new(200).set_body_string(SEMESTER_HTML))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/CjcxController/fianCjInfo"))
        .and(query_param("xn", "2025"))
        .and(query_param("xq", "2"))
        .respond_with(ResponseTemplate::new(200).set_body_string(SEMESTER_EMPTY_HTML))
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    let grade = query_year_grade_at(&client, &mut jar, &base, &format!("{base}/cas/login"), 2025)
        .await
        .expect("查询学年成绩");

    assert_eq!(grade.year.to_string(), "2025 ～ 2026");
    assert_eq!(grade.semesters.len(), 2);
    assert_eq!(grade.semesters[0].term, SemesterTerm::First);
    assert_eq!(grade.semesters[1].term, SemesterTerm::Second);
    assert_eq!(grade.semesters[0].gpa, decimal("4.00"));
    assert_eq!(grade.semesters[1].gpa, decimal("4.50"));
    assert_eq!(grade.gpa, decimal("4.25"));
    assert_eq!(grade.year_weighted_avg, Some(decimal("87.50")));
}

#[tokio::test]
async fn queries_all_grades_summary() {
    let server = MockServer::start().await;
    let base = server.uri();
    mount_mhub_login(&server, "session-1").await;
    Mock::given(method("GET"))
        .and(path("/CjcxController/lncjcx"))
        .respond_with(ResponseTemplate::new(200).set_body_string(ALL_GRADES_HTML))
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    let all = query_all_grades_at(&client, &mut jar, &base, &format!("{base}/cas/login"))
        .await
        .expect("查询历年成绩");

    assert_eq!(all.years.len(), 1);
    assert_eq!(all.years[0].semesters.len(), 2);
    assert_eq!(all.years[0].semesters[0].gpa, decimal("3.50"));
    assert_eq!(all.years[0].semesters[1].gpa, decimal("4.50"));
    assert_eq!(all.years[0].gpa, decimal("4.00"));
    assert_eq!(all.gpa, decimal("4.00"));
    assert_eq!(all.total_weighted_avg, Some(decimal("85.00")));
    assert_eq!(all.total_required_credits, Some(decimal("10.00")));
}

#[tokio::test]
async fn queries_all_grades_with_course_details() {
    let server = MockServer::start().await;
    let base = server.uri();
    mount_mhub_login(&server, "session-1").await;

    Mock::given(method("GET"))
        .and(path("/CjcxController/lncjcx"))
        .respond_with(ResponseTemplate::new(200).set_body_string(ALL_GRADES_HTML))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/CjcxController/fianCjInfo"))
        .and(query_param("xn", "2025"))
        .and(query_param("xq", "1"))
        .respond_with(ResponseTemplate::new(200).set_body_string(SEMESTER_HTML))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/CjcxController/fianCjInfo"))
        .and(query_param("xn", "2025"))
        .and(query_param("xq", "2"))
        .respond_with(ResponseTemplate::new(200).set_body_string(SEMESTER_EMPTY_HTML))
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    let all =
        query_all_grades_with_courses_at(&client, &mut jar, &base, &format!("{base}/cas/login"))
            .await
            .expect("查询全部成绩与课程明细");

    assert_eq!(all.years[0].semesters[0].courses.len(), 2);
    assert!(all.years[0].semesters[1].courses.is_empty());
    assert_eq!(all.years[0].semesters[0].gpa, decimal("4.00"));
    assert_eq!(all.years[0].semesters[1].gpa, decimal("4.50"));
    assert_eq!(all.gpa, decimal("4.25"));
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
    let err = query_all_grades_at(&client, &mut jar, &base, &format!("{base}/cas/login"))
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
async fn grade_without_session_is_auth_required() {
    let home = tempdir().expect("创建临时目录");
    for args in [
        vec!["grade", "semester"],
        vec!["grade", "year"],
        vec!["grade", "all"],
        vec!["grade", "all", "--gpa"],
    ] {
        let output = hust(home.path()).args(&args).output().expect("运行 hust");
        assert_eq!(output.status.code(), Some(3), "args: {args:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("错误：未登录"), "stderr: {stderr}");
    }
}

#[test]
fn grade_help_lists_subcommands_and_flags() {
    let home = tempdir().expect("创建临时目录");
    let output = hust(home.path())
        .args(["grade", "--help"])
        .output()
        .expect("运行 hust");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    for expected in ["semester", "year", "all"] {
        assert!(stdout.contains(expected), "缺少 {expected}：{stdout}");
    }

    let output = hust(home.path())
        .args(["grade", "all", "--help"])
        .output()
        .expect("运行 hust");
    assert!(output.status.success());
    assert!(String::from_utf8_lossy(&output.stdout).contains("--gpa"));
}

#[test]
fn grade_rejects_invalid_arguments() {
    let home = tempdir().expect("创建临时目录");
    let output = hust(home.path())
        .args(["grade", "semester", "--semester", "3"])
        .output()
        .expect("运行 hust");
    assert_eq!(output.status.code(), Some(2));

    let output = hust(home.path())
        .args(["grade", "year", "--year", "not-a-year"])
        .output()
        .expect("运行 hust");
    assert_eq!(output.status.code(), Some(2));
}
