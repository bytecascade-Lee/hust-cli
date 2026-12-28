use assert_cmd::Command;
use hust_cli_rs::providers::{hkwxy, phone};
use hust_cli_rs::state::cookies::{CookieJar, StoredCookie};
use hust_cli_rs::state::http::HttpClient;
use wiremock::matchers::{body_string_contains, header_regex, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

mod common;

use common::fixtures::fixture;

async fn mount_hkwxy_login(server: &MockServer) {
    let base = server.uri();
    Mock::given(method("GET"))
        .and(path("/cas/login"))
        .respond_with(
            ResponseTemplate::new(302)
                .insert_header("Location", format!("{base}/tp_up/v2?m=up&ticket=ST-1")),
        )
        .mount(server)
        .await;
    Mock::given(method("GET"))
        .and(path("/tp_up/v2"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header(
                    "Set-Cookie",
                    "JSESSIONID=session-new; Path=/tp_up; HttpOnly",
                )
                .set_body_string("<html><title>智慧华中大</title></html>"),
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
        path: "/tp_up".to_owned(),
        name: "JSESSIONID".to_owned(),
        value: value.to_owned(),
        secure: false,
        http_only: true,
        expired_at: None,
    });
}

#[tokio::test]
async fn fetches_phone_list_after_cas_login() {
    let server = MockServer::start().await;
    let base = server.uri();
    mount_hkwxy_login(&server).await;

    Mock::given(method("POST"))
        .and(path("/tp_up/apps/preferredPhoneNumber/list"))
        .and(header_regex("cookie", "JSESSIONID=session-new"))
        .and(body_string_contains(r#""keyword":"学工部""#))
        .and(body_string_contains(r#""unitId":"""#))
        .respond_with(ResponseTemplate::new(200).set_body_string(fixture("hkwxy/phone_list.json")))
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    let mut site = hkwxy::site_with(&client, &mut jar, &base, &format!("{base}/cas/login"));

    let entries = phone::fetch_phones(&mut site, "学工部")
        .await
        .expect("查询全校电话");
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].telephone, "0000-0000");
    assert_eq!(entries[0].unit_name, "示例办公室");
    assert_eq!(entries[1].telephone, "0000-0001");
    assert!(hust_cli_rs::auth::hkwxy::has_session_cookie(&jar, &base));
}

#[tokio::test]
async fn relogs_in_when_phone_request_redirects_to_cas() {
    let server = MockServer::start().await;
    let base = server.uri();
    mount_hkwxy_login(&server).await;

    Mock::given(method("POST"))
        .and(path("/tp_up/apps/preferredPhoneNumber/list"))
        .and(header_regex("cookie", "JSESSIONID=session-old"))
        .respond_with(ResponseTemplate::new(302).insert_header(
            "Location",
            format!("{base}/pass.hust.edu.cn/cas/login?service=x"),
        ))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/tp_up/apps/preferredPhoneNumber/list"))
        .and(header_regex("cookie", "JSESSIONID=session-new"))
        .respond_with(ResponseTemplate::new(200).set_body_string(fixture("hkwxy/phone_list.json")))
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    insert_session_cookie(&mut jar, &base, "session-old");
    let mut site = hkwxy::site_with(&client, &mut jar, &base, &format!("{base}/cas/login"));

    let entries = phone::fetch_phones(&mut site, "学工部")
        .await
        .expect("重新登录后查询全校电话");
    assert_eq!(entries.len(), 2);
    assert!(hust_cli_rs::auth::hkwxy::has_session_cookie(&jar, &base));
}

#[test]
fn phone_help_lists_keyword() {
    let output = Command::cargo_bin("hust")
        .expect("hust 二进制")
        .args(["phone", "--help"])
        .output()
        .expect("运行 hust");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("--keyword"), "stdout: {stdout}");
}
