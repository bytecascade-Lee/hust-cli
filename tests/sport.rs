use assert_cmd::Command;
use hust_cli_rs::auth::petyxy as petyxy_auth;
use hust_cli_rs::providers::petyxy::{self, SemesterId};
use hust_cli_rs::state::cookies::{CookieJar, StoredCookie};
use hust_cli_rs::state::http::HttpClient;
use wiremock::matchers::{header_regex, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

mod common;

use common::fixtures::fixture;

async fn mount_sport_login(server: &MockServer, pft_session: &str) {
    let base = server.uri();
    Mock::given(method("GET"))
        .and(path("/ggtypt/login"))
        .and(query_param("service", format!("{base}/pft/app/index")))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header(
                    "Set-Cookie",
                    "JSESSIONID=ggtypt-session; Path=/ggtypt; HttpOnly",
                )
                .set_body_string(
                    "<script>window.location.href='https://pass.hust.edu.cn/cas/login';</script>",
                ),
        )
        .mount(server)
        .await;
    Mock::given(method("GET"))
        .and(path("/cas/login"))
        .respond_with(
            ResponseTemplate::new(302)
                .insert_header("Location", format!("{base}/ggtypt/dologin?ticket=ST-1")),
        )
        .mount(server)
        .await;
    Mock::given(method("GET"))
        .and(path("/ggtypt/dologin"))
        .and(query_param("ticket", "ST-1"))
        .and(header_regex("cookie", "JSESSIONID=ggtypt-session"))
        .respond_with(
            ResponseTemplate::new(302)
                .insert_header("Location", format!("{base}/pft/app/index?ticket=ticket-1")),
        )
        .mount(server)
        .await;
    Mock::given(method("GET"))
        .and(path("/pft/app/index"))
        .and(query_param("ticket", "ticket-1"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header(
                    "Set-Cookie",
                    format!("JSESSIONID={pft_session}; Path=/pft; HttpOnly"),
                )
                .set_body_string("<html><title>华中大体育</title></html>"),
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
        path: "/pft".to_owned(),
        name: petyxy_auth::PETYXY_SESSION_COOKIE.to_owned(),
        value: value.to_owned(),
        secure: false,
        http_only: true,
        expired_at: None,
    });
}

async fn mount_current_result(server: &MockServer, cookie: &str) {
    Mock::given(method("GET"))
        .and(path("/pft/app/resultList"))
        .and(query_param("newPage", "1"))
        .and(header_regex("cookie", cookie))
        .respond_with(
            ResponseTemplate::new(200).set_body_string(fixture("petyxy/result_list.html")),
        )
        .mount(server)
        .await;
}

#[tokio::test]
async fn fetches_current_sport_report_after_cas_login() {
    let server = MockServer::start().await;
    let base = server.uri();
    mount_sport_login(&server, "pft-session").await;
    mount_current_result(&server, "JSESSIONID=pft-session").await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    let cas_login_url = format!("{base}/cas/login");
    let mut site = petyxy::site_with(&client, &mut jar, &base, &cas_login_url);

    let report = petyxy::fetch_report(&mut site, None)
        .await
        .expect("查询体测成绩");
    drop(site);

    assert_eq!(report.semester_name, "2001-2002学年第一学期");
    assert_eq!(
        report.semester_id.as_ref().map(SemesterId::as_str),
        Some("2001")
    );
    assert_eq!(report.semesters.len(), 3);
    assert_eq!(report.status.as_deref(), Some("正常"));
    assert_eq!(report.total.as_deref(), Some("78.5"));
    assert_eq!(report.items.len(), 12);

    let bmi = &report.items[2];
    assert_eq!(bmi.name, "BMI");
    assert_eq!(bmi.value, "20.8");
    assert_eq!(bmi.score.as_deref(), Some("100"));
    assert_eq!(bmi.rating.as_deref(), Some("正常"));

    let run = &report.items[7];
    assert_eq!(run.name, "1000米");
    assert_eq!(run.value, "4'30");
    assert_eq!(run.score.as_deref(), Some("0"));
    assert_eq!(run.rating.as_deref(), Some("不及格"));

    let vision = &report.items[9];
    assert_eq!(vision.name, "左/右视力");
    assert_eq!(vision.value, "5.0/5.0");
    assert_eq!(vision.score, None);

    assert!(petyxy_auth::has_session_cookie(&jar, &base));
}

#[tokio::test]
async fn fetches_requested_semester() {
    let server = MockServer::start().await;
    let base = server.uri();
    mount_sport_login(&server, "pft-session").await;
    Mock::given(method("GET"))
        .and(path("/pft/app/resultList"))
        .and(query_param("periodId", "20002"))
        .and(header_regex("cookie", "JSESSIONID=pft-session"))
        .respond_with(
            ResponseTemplate::new(200).set_body_string(fixture("petyxy/result_history.html")),
        )
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    let cas_login_url = format!("{base}/cas/login");
    let mut site = petyxy::site_with(&client, &mut jar, &base, &cas_login_url);
    let semester: SemesterId = "20002".parse().expect("解析体测学期编号");

    let report = petyxy::fetch_report(&mut site, Some(&semester))
        .await
        .expect("查询指定学期体测成绩");
    assert_eq!(report.semester_name, "2000-2001学年第二学期");
    assert_eq!(
        report.semester_id.as_ref().map(SemesterId::as_str),
        Some("20002")
    );
    assert_eq!(report.status.as_deref(), Some("缺项"));
    assert_eq!(report.total.as_deref(), Some("暂无"));
    assert_eq!(report.items.len(), 1);
    assert_eq!(report.items[0].name, "身高");
    assert_eq!(report.items[0].value, "暂无");
}

#[tokio::test]
async fn relogs_in_when_result_redirects_to_login() {
    let server = MockServer::start().await;
    let base = server.uri();
    mount_sport_login(&server, "pft-session-new").await;

    Mock::given(method("GET"))
        .and(path("/pft/app/resultList"))
        .and(header_regex("cookie", "JSESSIONID=pft-session-old"))
        .respond_with(ResponseTemplate::new(302).insert_header(
            "Location",
            format!("{base}/ggtypt/login?service={base}/pft/app/index"),
        ))
        .mount(&server)
        .await;
    mount_current_result(&server, "JSESSIONID=pft-session-new").await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    insert_session_cookie(&mut jar, &base, "pft-session-old");
    let cas_login_url = format!("{base}/cas/login");
    let mut site = petyxy::site_with(&client, &mut jar, &base, &cas_login_url);

    let report = petyxy::fetch_report(&mut site, None)
        .await
        .expect("重新登录后查询体测成绩");
    drop(site);
    assert_eq!(report.items.len(), 12);
    assert!(petyxy_auth::has_session_cookie(&jar, &base));
}

#[tokio::test]
async fn rejects_cas_login_page_without_session() {
    let server = MockServer::start().await;
    let base = server.uri();
    Mock::given(method("GET"))
        .and(path("/ggtypt/login"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header(
                    "Set-Cookie",
                    "JSESSIONID=ggtypt-session; Path=/ggtypt; HttpOnly",
                )
                .set_body_string("<html><title>登录</title></html>"),
        )
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/cas/login"))
        .respond_with(ResponseTemplate::new(200).set_body_string("<html>CAS 登录页</html>"))
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    let cas_login_url = format!("{base}/cas/login");
    let mut site = petyxy::site_with(&client, &mut jar, &base, &cas_login_url);

    let error = petyxy::fetch_report(&mut site, None)
        .await
        .expect_err("CAS 未登录应失败");
    assert!(
        error.message().contains("体育平台子系统登录失败"),
        "{error}"
    );
}

#[test]
fn sport_help_lists_semester_options() {
    let output = Command::cargo_bin("hust")
        .expect("hust 二进制")
        .args(["sport", "--help"])
        .output()
        .expect("运行 hust");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("--semester"), "stdout: {stdout}");
    assert!(stdout.contains("semesters"), "stdout: {stdout}");
}
