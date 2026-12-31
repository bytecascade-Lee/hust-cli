use hust_cli_rs::providers::smartcourse::course;
use hust_cli_rs::providers::smartcourse::outline::{self, TaskKind};
use hust_cli_rs::state::cookies::CookieJar;
use hust_cli_rs::state::http::HttpClient;
use wiremock::matchers::{header_regex, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

mod common;

use common::cookies::insert_cookie;
use common::fixtures::fixture;
use common::sites::mount_smartcourse_login;

fn demo_course() -> course::Course {
    course::parse_courses(&fixture("smartcourse/study_course.html")).expect("解析课程列表")[0]
        .clone()
}

fn mock_site<'a>(
    client: &'a HttpClient,
    jar: &'a mut CookieJar,
    base: &str,
) -> hust_cli_rs::providers::site::SiteClient<'a> {
    hust_cli_rs::providers::smartcourse::site_with(client, jar, base, &format!("{base}/cas/login"))
}

#[tokio::test]
async fn fetches_chapter_tree() {
    let server = MockServer::start().await;
    let base = server.uri();
    mount_smartcourse_login(&server).await;
    Mock::given(method("GET"))
        .and(path("/mooc-ans/mycourse/studentstudycourselist"))
        .and(query_param("courseId", "demo-cid-1"))
        .and(query_param("chapterId", "0"))
        .and(query_param("clazzid", "demo-class-1"))
        .and(query_param("cpi", "demo-person"))
        .and(query_param("mooc2", "1"))
        .and(header_regex("cookie", "fanyamoocs=session-new"))
        .respond_with(
            ResponseTemplate::new(200).set_body_string(fixture("smartcourse/chapter_tree.html")),
        )
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    let mut site = mock_site(&client, &mut jar, &base);

    let chapters = outline::fetch_chapters(&mut site, &demo_course())
        .await
        .expect("查询章节目录");
    drop(site);
    assert_eq!(chapters.len(), 2);
    assert_eq!(chapters[0].id, "100001");
    assert_eq!(chapters[0].title, "第一章 静力学");
    assert_eq!(chapters[0].number.as_deref(), Some("1"));
    assert_eq!(chapters[0].children.len(), 2);
    assert_eq!(chapters[0].children[0].id, "200001");
    assert_eq!(chapters[0].children[0].unfinished_count, Some(3));
    assert_eq!(chapters[0].children[0].completed, Some(false));
    assert_eq!(chapters[0].children[1].completed, Some(true));
    assert_eq!(
        outline::leaf_ids(&chapters),
        vec!["200001", "200002", "200003"]
    );
}

#[tokio::test]
async fn fetches_leaf_tasks_across_cards() {
    let server = MockServer::start().await;
    let base = server.uri();
    mount_smartcourse_login(&server).await;
    Mock::given(method("GET"))
        .and(path("/mooc-ans/mycourse/studentstudyAjax"))
        .and(query_param("courseId", "demo-cid-1"))
        .and(query_param("clazzid", "demo-class-1"))
        .and(query_param("chapterId", "200001"))
        .and(query_param("cpi", "demo-person"))
        .and(query_param("ut", "s"))
        .and(header_regex("cookie", "fanyamoocs=session-new"))
        .respond_with(
            ResponseTemplate::new(200).set_body_string(fixture("smartcourse/study_ajax.html")),
        )
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/mooc-ans/knowledge/cards"))
        .and(query_param("clazzid", "demo-class-1"))
        .and(query_param("courseid", "demo-cid-1"))
        .and(query_param("knowledgeid", "200001"))
        .and(query_param("num", "0"))
        .and(query_param("ut", "s"))
        .and(query_param("cpi", "demo-person"))
        .and(header_regex("cookie", "fanyamoocs=session-new"))
        .respond_with(
            ResponseTemplate::new(200).set_body_string(fixture("smartcourse/cards_0.html")),
        )
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/mooc-ans/knowledge/cards"))
        .and(query_param("clazzid", "demo-class-1"))
        .and(query_param("courseid", "demo-cid-1"))
        .and(query_param("knowledgeid", "200001"))
        .and(query_param("num", "1"))
        .and(header_regex("cookie", "fanyamoocs=session-new"))
        .respond_with(
            ResponseTemplate::new(200).set_body_string(fixture("smartcourse/cards_1.html")),
        )
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    let mut site = mock_site(&client, &mut jar, &base);

    let tasks = outline::fetch_leaf_tasks(&mut site, &demo_course(), "200001")
        .await
        .expect("抓取知识点任务点");
    drop(site);
    assert_eq!(tasks.len(), 3);
    assert_eq!(tasks[0].kind, TaskKind::Video);
    assert_eq!(tasks[0].name, "1.1 示例视频.mp4");
    assert_eq!(tasks[0].job_id.as_deref(), Some("job-v1"));
    assert_eq!(tasks[0].object_id.as_deref(), Some("obj-v1"));
    assert_eq!(tasks[0].size_bytes, Some(244039903));
    assert_eq!(tasks[0].duration_secs, Some(821));
    assert_eq!(tasks[0].played_ms, Some(120500));
    assert_eq!(tasks[0].completed, Some(false));
    assert_eq!(tasks[1].kind, TaskKind::Document);
    assert_eq!(tasks[1].job_id.as_deref(), Some("job-d1"));
    assert_eq!(tasks[1].completed, None);
    assert_eq!(tasks[2].kind, TaskKind::Work);
    assert_eq!(tasks[2].work_id.as_deref(), Some("work-1"));
    assert_eq!(tasks[2].name, "1.1 章节测验");
}

#[tokio::test]
async fn relogs_in_when_chapter_tree_redirects_to_passport() {
    let server = MockServer::start().await;
    let base = server.uri();
    mount_smartcourse_login(&server).await;
    Mock::given(method("GET"))
        .and(path("/mooc-ans/mycourse/studentstudycourselist"))
        .and(header_regex("cookie", "fanyamoocs=session-old"))
        .respond_with(ResponseTemplate::new(302).insert_header(
            "Location",
            format!("{base}/passport-smartcourse/login?refer=course"),
        ))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/mooc-ans/mycourse/studentstudycourselist"))
        .and(header_regex("cookie", "fanyamoocs=session-new"))
        .respond_with(
            ResponseTemplate::new(200).set_body_string(fixture("smartcourse/chapter_tree.html")),
        )
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    insert_cookie(
        &mut jar,
        &base,
        "/",
        hust_cli_rs::auth::smartcourse::SMARTCOURSE_SESSION_COOKIE,
        "session-old",
    );
    let mut site = mock_site(&client, &mut jar, &base);

    let chapters = outline::fetch_chapters(&mut site, &demo_course())
        .await
        .expect("重新登录后查询章节目录");
    drop(site);
    assert_eq!(chapters.len(), 2);
    assert!(hust_cli_rs::auth::smartcourse::has_session_cookie(
        &jar, &base
    ));
}
