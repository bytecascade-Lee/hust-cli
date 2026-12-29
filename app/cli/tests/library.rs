use assert_cmd::Command;
use hust_cli_rs::providers::library;
use hust_cli_rs::state::cookies::CookieJar;
use hust_cli_rs::state::http::HttpClient;
use wiremock::matchers::{header_regex, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

mod common;

use common::cookies::insert_cookie;
use common::fixtures::fixture;

async fn mount_library_login(server: &MockServer) {
    let base = server.uri();
    Mock::given(method("GET"))
        .and(path("/cas/login"))
        .respond_with(
            ResponseTemplate::new(302)
                .insert_header("Location", format!("{base}/login?ticket=ST-1")),
        )
        .mount(server)
        .await;
    Mock::given(method("GET"))
        .and(path("/login"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header(
                    "Set-Cookie",
                    "SmartLibraryUserSessionCookie=session-new; Path=/; HttpOnly",
                )
                .set_body_string("<html><title>华中科技大学图书馆</title></html>"),
        )
        .mount(server)
        .await;
}

async fn mount_loan_page(server: &MockServer, cookie: &str) {
    Mock::given(method("GET"))
        .and(path("/user/loan"))
        .and(header_regex("cookie", cookie))
        .respond_with(ResponseTemplate::new(200).set_body_string(fixture("library/loan.html")))
        .mount(server)
        .await;
}

fn current_query() -> String {
    serde_json::json!({
        "UserID": "U000000001",
        "UserKey": "2_67_U000000001_1",
        "SortField": "",
        "SortType": "",
    })
    .to_string()
}

fn history_query(page: u32) -> String {
    serde_json::json!({
        "UserID": "U000000001",
        "UserKey": "2_67_U000000001_1",
        "PageIndex": page,
        "SortField": "",
        "SortType": "",
    })
    .to_string()
}

#[tokio::test]
async fn fetches_current_and_history_after_cas_login() {
    let server = MockServer::start().await;
    let base = server.uri();
    mount_library_login(&server).await;
    mount_loan_page(&server, "SmartLibraryUserSessionCookie=session-new").await;

    let current_query = current_query();
    Mock::given(method("GET"))
        .and(path("/api/v1/user/getCurrentBorrowList"))
        .and(query_param("query", current_query.as_str()))
        .respond_with(ResponseTemplate::new(200).set_body_string(fixture("library/current.json")))
        .mount(&server)
        .await;

    let history_query = history_query(1);
    Mock::given(method("GET"))
        .and(path("/api/v1/user/GetHistoryBorrowList"))
        .and(query_param("query", history_query.as_str()))
        .respond_with(ResponseTemplate::new(200).set_body_string(fixture("library/history.json")))
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    let mut site = library::site_with(&client, &mut jar, &base, &format!("{base}/cas/login"));

    let current = library::fetch_current(&mut site)
        .await
        .expect("查询当前借阅");
    assert_eq!(current.books.len(), 2);
    assert_eq!(current.borrow_limit, Some(20));
    assert_eq!(current.books[0].title, "示例图书甲");
    assert_eq!(
        current.books[0].borrow_date.expect("借出日期").to_string(),
        "2001-12-27"
    );
    assert_eq!(current.books[1].renew_count, 1);

    let history = library::fetch_history(&mut site, 1)
        .await
        .expect("查询历史借阅");
    assert_eq!(history.books.len(), 2);
    assert_eq!(history.books[0].title, "示例图书丙");
    assert_eq!(
        history.books[0].return_date.expect("归还日期").to_string(),
        "2001-11-09"
    );
    assert_eq!(history.books[1].due_date, None);
    assert!(hust_cli_rs::auth::library::has_session_cookie(&jar, &base));
}

#[tokio::test]
async fn fetches_empty_history_when_result_is_null() {
    let server = MockServer::start().await;
    let base = server.uri();
    mount_library_login(&server).await;
    mount_loan_page(&server, "SmartLibraryUserSessionCookie=session-new").await;

    let history_query = history_query(1);
    Mock::given(method("GET"))
        .and(path("/api/v1/user/GetHistoryBorrowList"))
        .and(query_param("query", history_query.as_str()))
        .respond_with(
            ResponseTemplate::new(200).set_body_string(fixture("library/history_empty.json")),
        )
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    let mut site = library::site_with(&client, &mut jar, &base, &format!("{base}/cas/login"));

    let history = library::fetch_history(&mut site, 1)
        .await
        .expect("查询空历史借阅");
    assert!(history.books.is_empty());
}

#[tokio::test]
async fn relogs_in_when_loan_request_redirects_to_login() {
    let server = MockServer::start().await;
    let base = server.uri();
    mount_library_login(&server).await;

    Mock::given(method("GET"))
        .and(path("/user/loan"))
        .and(header_regex(
            "cookie",
            "SmartLibraryUserSessionCookie=session-old",
        ))
        .respond_with(ResponseTemplate::new(302).insert_header("Location", format!("{base}/login")))
        .mount(&server)
        .await;
    mount_loan_page(&server, "SmartLibraryUserSessionCookie=session-new").await;

    let current_query = current_query();
    Mock::given(method("GET"))
        .and(path("/api/v1/user/getCurrentBorrowList"))
        .and(query_param("query", current_query.as_str()))
        .respond_with(ResponseTemplate::new(200).set_body_string(fixture("library/current.json")))
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    insert_cookie(
        &mut jar,
        &base,
        "/",
        "SmartLibraryUserSessionCookie",
        "session-old",
    );
    let mut site = library::site_with(&client, &mut jar, &base, &format!("{base}/cas/login"));

    let current = library::fetch_current(&mut site)
        .await
        .expect("重新登录后查询当前借阅");
    assert_eq!(current.books.len(), 2);
    assert!(hust_cli_rs::auth::library::has_session_cookie(&jar, &base));
}

#[test]
fn library_help_lists_subcommands() {
    let output = Command::cargo_bin("hust")
        .expect("hust 二进制")
        .args(["library", "--help"])
        .output()
        .expect("运行 hust");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("current"), "stdout: {stdout}");
    assert!(stdout.contains("history"), "stdout: {stdout}");

    let history = Command::cargo_bin("hust")
        .expect("hust 二进制")
        .args(["library", "history", "--help"])
        .output()
        .expect("运行 hust");
    assert!(history.status.success());
    let history_stdout = String::from_utf8_lossy(&history.stdout);
    assert!(
        history_stdout.contains("--page"),
        "stdout: {history_stdout}"
    );
}
