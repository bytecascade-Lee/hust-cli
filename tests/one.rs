use hust_cli_rs::auth::one::{fetch_my_info_at, obtain_access_token_at};
use hust_cli_rs::error::ErrorKind;
use hust_cli_rs::state::cookies::CookieJar;
use hust_cli_rs::state::http::HttpClient;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const MY_INFO_JSON: &str = r#"{
    "code": 200,
    "msg": "操作成功",
    "data": {
        "DEVICES_LIST": [],
        "ID_NUMBER": "U000000001",
        "USER_SEX": "男",
        "WORKING_PLACE": null,
        "USER_NAME": "张三",
        "EMAIL": null,
        "ID_TYPE_NAME": "本科生",
        "UNIT_NAME": "示例学院",
        "MOBILE": null
    },
    "errorData": null
}"#;

#[tokio::test]
async fn obtains_access_token_and_fetches_my_info() {
    let server = MockServer::start().await;
    let base = server.uri();

    Mock::given(method("GET"))
        .and(path("/cas/login"))
        .respond_with(ResponseTemplate::new(302).insert_header(
            "Location",
            "/cas/oauth2.0/authorize?client_id=nup&response_type=code",
        ))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/cas/oauth2.0/authorize"))
        .respond_with(
            ResponseTemplate::new(302).insert_header("Location", "/cas.html?code=test-code"),
        )
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/apim/sems-authc/oauth2/casToken/test-code/nup"))
        .respond_with(
            ResponseTemplate::new(200).set_body_string(
                r#"{"code":200,"msg":"操作成功","data":{"accessToken":"tok-123"}}"#,
            ),
        )
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/apim/sems-tp-nup/infoData/getMyInfo"))
        .and(header("authorization", "Bearer tok-123"))
        .and(header("content-type", "application/json;charset=UTF-8"))
        .respond_with(ResponseTemplate::new(200).set_body_string(MY_INFO_JSON))
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();

    let token = obtain_access_token_at(&client, &mut jar, &format!("{base}/cas/login"), &base)
        .await
        .expect("获取 accessToken");
    assert_eq!(token, "tok-123");
    assert!(
        jar.cookies
            .iter()
            .any(|c| c.name == "accessToken" && c.value == "tok-123" && c.path == "/")
    );

    let info = fetch_my_info_at(&client, &mut jar, &base, &token)
        .await
        .expect("获取用户信息");
    assert_eq!(info.name.as_deref(), Some("张三"));
    assert_eq!(info.id_number.as_deref(), Some("U000000001"));
    assert_eq!(info.identity.as_deref(), Some("本科生"));
    assert_eq!(info.unit.as_deref(), Some("示例学院"));
    assert_eq!(info.sex.as_deref(), Some("男"));
    assert_eq!(info.email, None);

    let requests = server.received_requests().await.expect("记录请求");
    let info_request = requests
        .iter()
        .find(|req| req.url.path() == "/apim/sems-tp-nup/infoData/getMyInfo")
        .expect("记录用户信息请求");
    assert_eq!(info_request.method, "POST");
    assert_eq!(
        info_request
            .headers
            .get("cookie")
            .and_then(|v| v.to_str().ok()),
        Some("accessToken=tok-123")
    );
    assert_eq!(
        info_request
            .headers
            .get("referer")
            .and_then(|v| v.to_str().ok()),
        Some(format!("{base}/").as_str())
    );
    assert_eq!(String::from_utf8_lossy(&info_request.body), "{}");
}

#[tokio::test]
async fn token_exchange_reports_upstream_error() {
    let server = MockServer::start().await;
    let base = server.uri();

    Mock::given(method("GET"))
        .and(path("/cas/login"))
        .respond_with(
            ResponseTemplate::new(302)
                .insert_header("Location", "/cas.html?service=x&code=bad-code"),
        )
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/apim/sems-authc/oauth2/casToken/bad-code/nup"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_string(r#"{"code":500,"msg":"授权码无效","data":null}"#),
        )
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    let err = obtain_access_token_at(&client, &mut jar, &format!("{base}/cas/login"), &base)
        .await
        .expect_err("应当失败");

    assert_eq!(err.kind(), ErrorKind::Upstream);
    assert!(err.message().contains("授权码无效"), "{}", err.message());
}

#[tokio::test]
async fn oauth_without_redirect_reports_session_expired() {
    let server = MockServer::start().await;
    let base = server.uri();

    Mock::given(method("GET"))
        .and(path("/cas/login"))
        .respond_with(ResponseTemplate::new(200).set_body_string("<html>login</html>"))
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    let err = obtain_access_token_at(&client, &mut jar, &format!("{base}/cas/login"), &base)
        .await
        .expect_err("应当失败");

    assert_eq!(err.kind(), ErrorKind::Upstream);
    assert!(
        err.message().contains("会话可能已失效"),
        "{}",
        err.message()
    );
}

#[tokio::test]
async fn my_info_api_error_is_upstream_error() {
    let server = MockServer::start().await;
    let base = server.uri();

    Mock::given(method("POST"))
        .and(path("/apim/sems-tp-nup/infoData/getMyInfo"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_string(r#"{"code":401,"msg":"未登录","data":null}"#),
        )
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    let err = fetch_my_info_at(&client, &mut jar, &base, "tok")
        .await
        .expect_err("应当失败");

    assert_eq!(err.kind(), ErrorKind::Upstream);
    assert!(err.message().contains("未登录"), "{}", err.message());
}
