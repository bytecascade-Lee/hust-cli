use assert_cmd::Command;
use hust_cli_rs::providers::register;
use hust_cli_rs::state::cookies::CookieJar;
use hust_cli_rs::state::http::HttpClient;
use wiremock::matchers::{header_regex, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

mod common;

use common::cookies::insert_cookie;
use common::fixtures::fixture;

async fn mount_register_login(server: &MockServer) {
    let base = server.uri();
    Mock::given(method("GET"))
        .and(path("/cas/login"))
        .respond_with(
            ResponseTemplate::new(302)
                .insert_header("Location", format!("{base}/caslogin?ticket=ST-1")),
        )
        .mount(server)
        .await;
    Mock::given(method("GET"))
        .and(path("/caslogin"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("Set-Cookie", "JSESSIONID=session-new; Path=/; HttpOnly")
                .set_body_string("<html><title>学生注册与基本信息管理系统</title></html>"),
        )
        .mount(server)
        .await;
}

#[tokio::test]
async fn fetches_registrations_after_cas_login() {
    let server = MockServer::start().await;
    let base = server.uri();
    mount_register_login(&server).await;

    Mock::given(method("GET"))
        .and(path("/Query/Zcztxx"))
        .and(header_regex("cookie", "JSESSIONID=session-new"))
        .respond_with(
            ResponseTemplate::new(200).set_body_string(fixture("register/register_info.html")),
        )
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    let mut site = register::site_with(&client, &mut jar, &base, &format!("{base}/cas/login"));

    let registrations = register::fetch_registrations(&mut site)
        .await
        .expect("查询学期注册信息");
    assert_eq!(registrations.len(), 3);
    assert_eq!(registrations[0].term, "2001年秋季");
    assert_eq!(registrations[0].class_name, None);
    assert_eq!(registrations[0].status, "已注册");
    assert_eq!(
        registrations[0]
            .registered_at
            .expect("注册时间")
            .to_string(),
        "2001-10-08T00:00:00"
    );
    assert!(hust_cli_rs::auth::register::has_session_cookie(&jar, &base));
}

#[tokio::test]
async fn relogs_in_when_register_request_redirects_to_login() {
    let server = MockServer::start().await;
    let base = server.uri();
    mount_register_login(&server).await;

    Mock::given(method("GET"))
        .and(path("/Query/Zcztxx"))
        .and(header_regex("cookie", "JSESSIONID=session-old"))
        .respond_with(ResponseTemplate::new(302).insert_header("Location", format!("{base}/login")))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/Query/Zcztxx"))
        .and(header_regex("cookie", "JSESSIONID=session-new"))
        .respond_with(
            ResponseTemplate::new(200).set_body_string(fixture("register/register_info.html")),
        )
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    insert_cookie(&mut jar, &base, "/", "JSESSIONID", "session-old");
    let mut site = register::site_with(&client, &mut jar, &base, &format!("{base}/cas/login"));

    let registrations = register::fetch_registrations(&mut site)
        .await
        .expect("重新登录后查询学期注册信息");
    assert_eq!(registrations.len(), 3);
    assert!(hust_cli_rs::auth::register::has_session_cookie(&jar, &base));
}

#[test]
fn register_help_describes_registration() {
    let output = Command::cargo_bin("hust")
        .expect("hust 二进制")
        .args(["register", "--help"])
        .output()
        .expect("运行 hust");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("注册"), "stdout: {stdout}");
}
