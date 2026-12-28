use hust_cli_rs::auth::smartcourse as smartcourse_auth;
use hust_cli_rs::common::semester::SemesterCode;
use hust_cli_rs::providers::smartcourse::{self, course};
use hust_cli_rs::state::cookies::{CookieJar, StoredCookie};
use hust_cli_rs::state::http::HttpClient;
use wiremock::matchers::{header, header_regex, method, path, query_param};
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

async fn mount_course_page(server: &MockServer, cookie: &str) {
    Mock::given(method("GET"))
        .and(path("/fyportal-smartcourse/wfw/courselist/course3"))
        .and(header_regex("cookie", cookie))
        .respond_with(
            ResponseTemplate::new(200).set_body_string(fixture("smartcourse/course3.html")),
        )
        .mount(server)
        .await;
}

async fn mount_study_courses(
    server: &MockServer,
    cookie: &str,
    section_id: &str,
    semester_num: &str,
) {
    let base = server.uri();
    Mock::given(method("GET"))
        .and(path(
            "/fyportal-smartcourse/fyportal/wfw/courselist/getStudyCourse",
        ))
        .and(query_param("searchKcxzid", ""))
        .and(query_param("moreplat", "0"))
        .and(query_param("sectionId", section_id))
        .and(query_param("semesterNum", semester_num))
        .and(query_param("coursesource", "0"))
        .and(query_param("coursename", ""))
        .and(query_param("searchkkstatus", "0"))
        .and(query_param("belongSchoolId", "0"))
        .and(query_param("labelid", "0"))
        .and(header("x-requested-with", "XMLHttpRequest"))
        .and(header(
            "referer",
            format!("{base}/fyportal-smartcourse/wfw/courselist/course3").as_str(),
        ))
        .and(header_regex("cookie", cookie))
        .respond_with(
            ResponseTemplate::new(200).set_body_string(fixture("smartcourse/study_course.html")),
        )
        .mount(server)
        .await;
}

#[tokio::test]
async fn fetches_study_courses_for_current_semester() {
    let server = MockServer::start().await;
    let base = server.uri();
    mount_smartcourse_login(&server).await;
    mount_course_page(&server, "fanyamoocs=session-new").await;
    mount_study_courses(&server, "fanyamoocs=session-new", "14", "20011").await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    let cas_login_url = format!("{base}/cas/login");
    let mut site = smartcourse::site_with(&client, &mut jar, &base, &cas_login_url);

    let list = course::fetch_study_courses(&mut site, None)
        .await
        .expect("查询我学的课");
    drop(site);
    assert_eq!(list.semester.section_id, "14");
    assert_eq!(list.semester.code.as_str(), "20011");
    assert_eq!(list.semester.name, "2001-2002第一学期");
    assert_eq!(list.courses.len(), 2);
    assert_eq!(list.courses[0].name, "示例课程甲");
    assert_eq!(list.courses[0].credits, Some(3.into()));
    assert_eq!(list.courses[0].hours, Some(48));
    assert_eq!(list.courses[1].name, "示例课程乙");
    assert_eq!(list.courses[1].hours, Some(40));
    assert!(smartcourse_auth::has_session_cookie(&jar, &base));
}

#[tokio::test]
async fn uses_requested_semester_section_id() {
    let server = MockServer::start().await;
    let base = server.uri();
    mount_smartcourse_login(&server).await;
    mount_course_page(&server, "fanyamoocs=session-new").await;
    mount_study_courses(&server, "fanyamoocs=session-new", "13", "20002").await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    let code: SemesterCode = "20002".parse().expect("构造学期代码");
    let mut site = smartcourse::site_with(&client, &mut jar, &base, &format!("{base}/cas/login"));
    let list = course::fetch_study_courses(&mut site, Some(&code))
        .await
        .expect("查询指定学期课程");

    assert_eq!(list.semester.section_id, "13");
    assert_eq!(list.semester.code.as_str(), "20002");
    assert_eq!(list.semester.name, "2000-2001第二学期");
    assert_eq!(list.courses.len(), 2);
}

#[tokio::test]
async fn relogs_in_when_course_page_redirects_to_login() {
    let server = MockServer::start().await;
    let base = server.uri();
    mount_smartcourse_login(&server).await;

    Mock::given(method("GET"))
        .and(path("/fyportal-smartcourse/wfw/courselist/course3"))
        .and(header_regex("cookie", "fanyamoocs=session-old"))
        .respond_with(ResponseTemplate::new(302).insert_header(
            "Location",
            format!("{base}/mh-smartcourse/?loginType=4&newversion=true&fid=1731"),
        ))
        .mount(&server)
        .await;
    mount_course_page(&server, "fanyamoocs=session-new").await;
    mount_study_courses(&server, "fanyamoocs=session-new", "14", "20011").await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    insert_session_cookie(&mut jar, &base, "session-old");
    let mut site = smartcourse::site_with(&client, &mut jar, &base, &format!("{base}/cas/login"));

    let list = course::fetch_study_courses(&mut site, None)
        .await
        .expect("重新登录后查询课程");
    drop(site);
    assert_eq!(list.courses.len(), 2);
    assert!(smartcourse_auth::has_session_cookie(&jar, &base));
}
