use hust_cli_rs::auth::smartcourse as smartcourse_auth;
use hust_cli_rs::providers::smartcourse;
use hust_cli_rs::state::cookies::{CookieJar, StoredCookie};
use hust_cli_rs::state::http::HttpClient;
use wiremock::matchers::{header_regex, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

mod common;

use common::fixtures::fixture;

async fn mount_smartcourse_login(server: &MockServer) {
    let base = server.uri();
    Mock::given(method("GET"))
        .and(path("/cas/login"))
        .respond_with(
            ResponseTemplate::new(302)
                .insert_header("Location", format!("{base}/fyportal-smartcourse/sso/hust")),
        )
        .mount(server)
        .await;
    Mock::given(method("GET"))
        .and(path("/fyportal-smartcourse/sso/hust"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("Set-Cookie", "fanyamoocs=session-new; Path=/; HttpOnly")
                .set_body_string("<html><title>首页</title></html>"),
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
        path: "/".to_owned(),
        name: smartcourse_auth::SMARTCOURSE_SESSION_COOKIE.to_owned(),
        value: value.to_owned(),
        secure: false,
        http_only: true,
        expired_at: None,
    });
}

#[tokio::test]
async fn fetches_all_homework_pages_after_cas_login() {
    let server = MockServer::start().await;
    let base = server.uri();
    mount_smartcourse_login(&server).await;

    Mock::given(method("GET"))
        .and(path("/mooc-smartcourse/mooc-ans/mooc2/work/all-task"))
        .and(query_param("pageNum", "1"))
        .and(header_regex("cookie", "fanyamoocs=session-new"))
        .respond_with(
            ResponseTemplate::new(200).set_body_string(fixture("smartcourse/all_task_1.html")),
        )
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/mooc-smartcourse/mooc-ans/mooc2/work/all-task"))
        .and(query_param("pageNum", "2"))
        .and(header_regex("cookie", "fanyamoocs=session-new"))
        .respond_with(
            ResponseTemplate::new(200).set_body_string(fixture("smartcourse/all_task_2.html")),
        )
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    let cas_login_url = format!("{base}/cas/login");
    let mut site = smartcourse::site_with(&client, &mut jar, &base, &cas_login_url);

    let pages = smartcourse::fetch_all_pages(&mut site)
        .await
        .expect("查询全部作业页");
    drop(site);
    assert_eq!(pages.len(), 2);
    assert_eq!(pages[0].page, 1);
    assert_eq!(pages[0].total_pages, 2);
    assert_eq!(pages[0].items.len(), 2);
    assert_eq!(pages[0].items[0].title, "第一章作业");
    assert_eq!(pages[0].items[0].course, "《示例课程》");
    assert_eq!(pages[0].items[0].status, "未提交");
    assert_eq!(pages[0].items[0].time.as_deref(), Some("剩余10小时30分钟"));
    assert_eq!(pages[1].items.len(), 1);
    assert_eq!(pages[1].items[0].title, "第三章作业");
    assert_eq!(pages[1].items[0].status, "待批阅");
    assert!(smartcourse_auth::has_session_cookie(&jar, &base));
}

#[tokio::test]
async fn relogs_in_when_homework_request_redirects_to_passport() {
    let server = MockServer::start().await;
    let base = server.uri();
    mount_smartcourse_login(&server).await;

    Mock::given(method("GET"))
        .and(path("/mooc-smartcourse/mooc-ans/mooc2/work/all-task"))
        .and(query_param("pageNum", "1"))
        .and(header_regex("cookie", "fanyamoocs=session-old"))
        .respond_with(ResponseTemplate::new(302).insert_header(
            "Location",
            format!("{base}/passport-smartcourse/login?refer=work"),
        ))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/mooc-smartcourse/mooc-ans/mooc2/work/all-task"))
        .and(query_param("pageNum", "1"))
        .and(header_regex("cookie", "fanyamoocs=session-new"))
        .respond_with(
            ResponseTemplate::new(200).set_body_string(fixture("smartcourse/all_task_1.html")),
        )
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    insert_session_cookie(&mut jar, &base, "session-old");
    let mut site = smartcourse::site_with(&client, &mut jar, &base, &format!("{base}/cas/login"));

    let page = smartcourse::fetch_page(&mut site, 1)
        .await
        .expect("查询首页作业");
    drop(site);
    assert_eq!(page.items.len(), 2);
    assert_eq!(page.items[0].title, "第一章作业");
    assert!(smartcourse_auth::has_session_cookie(&jar, &base));
}
