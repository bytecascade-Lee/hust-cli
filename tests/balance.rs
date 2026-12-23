use assert_cmd::Command;
use common::app_paths::test_home;
use hust_cli_rs::auth::one as one_auth;
use hust_cli_rs::providers::one::{fetch_balance_at, fetch_balance_with_refresh};
use hust_cli_rs::state::cookies::{CookieJar, StoredCookie};
use hust_cli_rs::state::http::HttpClient;
use wiremock::matchers::{header, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

mod common;

const BALANCE_JSON: &str = r#"{
    "code": 200,
    "msg": "操作成功",
    "data": {
        "SCHOOL_CARD": "88.50",
        "INTERNET_FEES": "20.00"
    }
}"#;

const SCENE_JSON: &str = r#"{
    "code": 200,
    "msg": "操作成功",
    "data": {
        "SCENE": {
            "TEMPLATE": [
                { "TEMPLATE_ID": "scene-1", "TEMPLATE_NAME": "我的首页" }
            ]
        }
    }
}"#;

async fn mount_scene(server: &MockServer) {
    Mock::given(method("POST"))
        .and(path("/apim/sems-tp-nup/homePage/sceneData"))
        .respond_with(ResponseTemplate::new(200).set_body_string(SCENE_JSON))
        .mount(server)
        .await;
}

fn insert_access_token(jar: &mut CookieJar, one_base_url: &str, token: &str) {
    let domain = url::Url::parse(one_base_url)
        .expect("解析 mock 地址")
        .host_str()
        .expect("存在主机名")
        .to_owned();
    jar.insert_cookie(StoredCookie {
        domain,
        path: "/".to_owned(),
        name: "accessToken".to_owned(),
        value: token.to_owned(),
        secure: false,
        http_only: false,
        expired_at: None,
    });
}

fn hust(home: &std::path::Path) -> Command {
    let mut cmd = Command::cargo_bin("hust").expect("hust 二进制");
    cmd.env("HUST_CLI_HOME", home);
    cmd
}

#[tokio::test]
async fn fetches_balance_and_sends_bearer_token() {
    let server = MockServer::start().await;
    let base = server.uri();
    mount_scene(&server).await;

    Mock::given(method("POST"))
        .and(path("/apim/sems-tp-nup/card/balance/getHustPersonBalance"))
        .and(header("authorization", "Bearer tok-123"))
        .and(header("sceneid", "scene-1"))
        .and(header("content-type", "application/json;charset=UTF-8"))
        .respond_with(ResponseTemplate::new(200).set_body_string(BALANCE_JSON))
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    let balance = fetch_balance_at(&client, &mut jar, &base, "tok-123")
        .await
        .expect("查询余额");

    assert_eq!(balance.school_card.to_string(), "88.50");
    assert_eq!(balance.internet_fees.to_string(), "20.00");

    let requests = server.received_requests().await.expect("记录请求");
    let request = requests
        .iter()
        .find(|req| req.url.path().ends_with("/getHustPersonBalance"))
        .expect("存在余额请求");
    assert_eq!(
        request.headers.get("referer").and_then(|v| v.to_str().ok()),
        Some(format!("{base}/").as_str())
    );
    assert_eq!(String::from_utf8_lossy(&request.body), "{}");
}

#[tokio::test]
async fn refreshes_expired_access_token_and_retries() {
    let server = MockServer::start().await;
    let base = server.uri();
    mount_scene(&server).await;

    Mock::given(method("GET"))
        .and(path("/cas/login"))
        .respond_with(
            ResponseTemplate::new(302)
                .insert_header("Location", "/cas/oauth2.0/authorize?client_id=nup"),
        )
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/cas/oauth2.0/authorize"))
        .respond_with(
            ResponseTemplate::new(302).insert_header("Location", "/cas.html?code=refresh-code"),
        )
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/apim/sems-authc/oauth2/casToken/refresh-code/nup"))
        .respond_with(
            ResponseTemplate::new(200).set_body_string(
                r#"{"code":200,"msg":"操作成功","data":{"accessToken":"tok-new"}}"#,
            ),
        )
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/apim/sems-tp-nup/card/balance/getHustPersonBalance"))
        .and(header("authorization", "Bearer tok-old"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_string(r#"{"code":401,"msg":"登录已过期","data":null}"#),
        )
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/apim/sems-tp-nup/card/balance/getHustPersonBalance"))
        .and(header("authorization", "Bearer tok-new"))
        .respond_with(ResponseTemplate::new(200).set_body_string(BALANCE_JSON))
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    insert_access_token(&mut jar, &base, "tok-old");

    let fetched =
        fetch_balance_with_refresh(&client, &mut jar, &base, &format!("{base}/cas/login"))
            .await
            .expect("刷新后查询余额");

    assert!(fetched.refreshed_token);
    assert_eq!(fetched.balance.school_card.to_string(), "88.50");
    assert_eq!(
        one_auth::access_token_cookie(&jar).as_deref(),
        Some("tok-new")
    );

    let balance_requests: Vec<_> = server
        .received_requests()
        .await
        .expect("记录请求")
        .into_iter()
        .filter(|req| req.url.path().ends_with("/getHustPersonBalance"))
        .collect();
    assert_eq!(balance_requests.len(), 2);
}

#[tokio::test]
async fn missing_access_token_triggers_refresh_before_query() {
    let server = MockServer::start().await;
    let base = server.uri();
    mount_scene(&server).await;

    Mock::given(method("GET"))
        .and(path("/cas/login"))
        .respond_with(
            ResponseTemplate::new(302)
                .insert_header("Location", "/cas.html?service=x&code=first-code"),
        )
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/apim/sems-authc/oauth2/casToken/first-code/nup"))
        .respond_with(
            ResponseTemplate::new(200).set_body_string(
                r#"{"code":200,"msg":"操作成功","data":{"accessToken":"tok-first"}}"#,
            ),
        )
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/apim/sems-tp-nup/card/balance/getHustPersonBalance"))
        .and(header("authorization", "Bearer tok-first"))
        .respond_with(ResponseTemplate::new(200).set_body_string(BALANCE_JSON))
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    let fetched =
        fetch_balance_with_refresh(&client, &mut jar, &base, &format!("{base}/cas/login"))
            .await
            .expect("刷新后查询余额");

    assert!(fetched.refreshed_token);
    assert_eq!(
        one_auth::access_token_cookie(&jar).as_deref(),
        Some("tok-first")
    );
}

#[tokio::test]
async fn balance_without_session_is_auth_required() {
    let home = test_home();
    let output = hust(home.path())
        .args(["balance"])
        .output()
        .expect("运行 hust");

    assert_eq!(output.status.code(), Some(3));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("错误：未登录"), "stderr: {stderr}");
    assert!(stderr.contains("hust auth login"), "stderr: {stderr}");
}

#[test]
fn balance_help_lists_partial_subcommands() {
    let home = test_home();
    let output = hust(home.path())
        .args(["balance", "--help"])
        .output()
        .expect("运行 hust");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("card"), "stdout: {stdout}");
    assert!(stdout.contains("net"), "stdout: {stdout}");
}
