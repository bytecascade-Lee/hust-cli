use common::app_paths::test_home;
use common::cli::hust;
use hust_cli_rs::auth::session;
use hust_cli_rs::auth::store::file::FileStore;
use hust_cli_rs::error::ErrorKind;
use hust_cli_rs::providers::sdhq;
use hust_cli_rs::state::cookies::CookieJar;
use hust_cli_rs::state::http::HttpClient;
use std::str::FromStr;
use wiremock::matchers::{header_regex, method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

mod common;

use common::cookies::insert_cookie;
use common::fixtures::fixture;

const AUTH_EXPIRED_JSON: &str = r#"{"result":0,"timeStamp":"2026-12-28T15:22:39.2336355+08:00","msg":"The identity authentication has expired. Please login Hust micro campus！"}"#;

async fn mount_sdhq_login(server: &MockServer) {
    let base = server.uri();
    Mock::given(method("GET"))
        .and(path("/cas/login"))
        .respond_with(ResponseTemplate::new(302).insert_header(
            "Location",
            format!("{base}/MobileUtilityPay/cas/neusoftcas.aspx"),
        ))
        .mount(server)
        .await;
    Mock::given(method("GET"))
        .and(path("/MobileUtilityPay/cas/neusoftcas.aspx"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("Set-Cookie", "ASP.NET_SessionId=sdhq-session; Path=/")
                .set_body_string(fixture("common/ok.html")),
        )
        .mount(server)
        .await;
}

#[tokio::test]
async fn fetches_all_electricity_endpoints_with_signed_headers() {
    let server = MockServer::start().await;
    let base = server.uri();
    mount_sdhq_login(&server).await;

    Mock::given(method("GET"))
        .and(path(
            "/MobileUtilityPay/PurchaseWebService.asmx/getAreaInfo",
        ))
        .and(query_param("areaType", "0"))
        .respond_with(ResponseTemplate::new(200).set_body_string(fixture("sdhq/areas.xml")))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(
            "/MobileUtilityPay/PurchaseWebService.asmx/getArchitectureInfo",
        ))
        .and(query_param("Area_ID", "0005"))
        .respond_with(ResponseTemplate::new(200).set_body_string(fixture("sdhq/buildings.xml")))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(
            "/MobileUtilityPay/PurchaseWebService.asmx/getRoomInfo",
        ))
        .and(query_param("Architecture_ID", "000068"))
        .and(query_param("Floor", "5"))
        .respond_with(ResponseTemplate::new(200).set_body_string(fixture("sdhq/rooms.xml")))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(
            "/MobileUtilityPay/PurchaseWebService.asmx/getRoomMeterInfo",
        ))
        .and(query_param("Room_ID", "ROOM-001"))
        .respond_with(ResponseTemplate::new(200).set_body_string(fixture("sdhq/room_meter.xml")))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(
            "/MobileUtilityPay/PurchaseWebService.asmx/getReserveHKAM",
        ))
        .and(query_param("AmMeter_ID", "METER-001"))
        .respond_with(ResponseTemplate::new(200).set_body_string(fixture("sdhq/electricity.xml")))
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    let cas_login_url = format!("{base}/cas/login");
    let mut site = sdhq::site_with(&client, &mut jar, &base, &cas_login_url);

    let areas = sdhq::get_areas(&mut site).await.expect("查询区域");
    assert_eq!(areas.len(), 1);
    assert_eq!(areas[0].id, "0005");
    assert_eq!(areas[0].name, "测试公寓");

    let buildings = sdhq::get_buildings(&mut site, "0005")
        .await
        .expect("查询楼栋");
    assert_eq!(buildings.len(), 1);
    assert_eq!(buildings[0].id, "000068");
    assert_eq!(buildings[0].stories, 6);

    let rooms = sdhq::get_rooms(&mut site, "000068", 5)
        .await
        .expect("查询房间");
    assert_eq!(rooms.len(), 1);
    assert_eq!(rooms[0].id, "ROOM-001");
    assert_eq!(rooms[0].name, "501");

    let meter = sdhq::get_room_meter_info(&mut site, "ROOM-001")
        .await
        .expect("查询电表");
    assert_eq!(meter.room_addr, "测试公寓·测试楼栋·5层·501");
    assert_eq!(meter.meter_id, "METER-001");

    let data = sdhq::get_electricity_balance(&mut site, "METER-001")
        .await
        .expect("查询电费");
    assert_eq!(
        data.remain_power,
        rust_decimal::Decimal::from_str("12.34").unwrap()
    );
    assert_eq!(data.unit, "度");
    assert_eq!(data.state, "电表--在线");
    assert_eq!(data.read_time.date().to_string(), "2001-12-20");
    assert_eq!(data.read_time.time().to_string(), "00:00:00");
    assert_eq!(
        data.base_price,
        Some(rust_decimal::Decimal::from_str("0.5800").unwrap())
    );

    let requests = server.received_requests().await.expect("记录请求");
    let electricity_request = requests
        .iter()
        .find(|request| request.url.path().ends_with("/getReserveHKAM"))
        .expect("记录电费请求");
    let auth_token = electricity_request
        .headers
        .get("x-authtoken")
        .and_then(|value| value.to_str().ok())
        .expect("存在 X-AuthToken");
    assert!(auth_token.starts_with("04"));
    let timestamp = electricity_request
        .headers
        .get("x-timestamp")
        .and_then(|value| value.to_str().ok())
        .expect("存在 X-Timestamp");
    assert!(timestamp.chars().all(|c| c.is_ascii_digit()));
    let signature = electricity_request
        .headers
        .get("x-signature")
        .and_then(|value| value.to_str().ok())
        .expect("存在 X-Signature");
    assert_eq!(signature.len(), 64);
    assert!(
        electricity_request
            .headers
            .get("user-agent")
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| value.contains("wxwork"))
    );
    assert_eq!(
        electricity_request
            .headers
            .get("referer")
            .and_then(|value| value.to_str().ok()),
        Some("http://sdhq.hust.edu.cn/MobileUtilityPay/hust/")
    );
}

#[tokio::test]
async fn api_error_xml_is_reported_as_upstream_error() {
    let server = MockServer::start().await;
    let base = server.uri();
    mount_sdhq_login(&server).await;
    Mock::given(method("GET"))
        .and(path(
            "/MobileUtilityPay/PurchaseWebService.asmx/getAreaInfo",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_string(fixture("sdhq/error.xml")))
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    let mut site = sdhq::site_with(&client, &mut jar, &base, &format!("{base}/cas/login"));
    let err = sdhq::get_areas(&mut site).await.expect_err("应当失败");
    assert_eq!(err.kind(), ErrorKind::Upstream);
    assert!(err.message().contains("测试错误"), "{}", err.message());
}

#[tokio::test]
async fn relogs_in_when_sdhq_returns_auth_expired_json() {
    let server = MockServer::start().await;
    let base = server.uri();
    mount_sdhq_login(&server).await;

    Mock::given(method("GET"))
        .and(path(
            "/MobileUtilityPay/PurchaseWebService.asmx/getReserveHKAM",
        ))
        .and(query_param("AmMeter_ID", "METER-001"))
        .and(header_regex("cookie", "ASP.NET_SessionId=sdhq-old"))
        .respond_with(ResponseTemplate::new(200).set_body_string(AUTH_EXPIRED_JSON))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(
            "/MobileUtilityPay/PurchaseWebService.asmx/getReserveHKAM",
        ))
        .and(query_param("AmMeter_ID", "METER-001"))
        .and(header_regex("cookie", "ASP.NET_SessionId=sdhq-session"))
        .respond_with(ResponseTemplate::new(200).set_body_string(fixture("sdhq/electricity.xml")))
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    insert_cookie(&mut jar, &base, "/", "ASP.NET_SessionId", "sdhq-old");
    let mut site = sdhq::site_with(&client, &mut jar, &base, &format!("{base}/cas/login"));

    let data = sdhq::get_electricity_balance(&mut site, "METER-001")
        .await
        .expect("重新登录后查询电费");
    assert_eq!(
        data.remain_power,
        rust_decimal::Decimal::from_str("12.34").unwrap()
    );
    assert!(
        jar.cookies
            .iter()
            .any(|cookie| { cookie.name == "ASP.NET_SessionId" && cookie.value == "sdhq-session" })
    );

    let requests = server.received_requests().await.expect("记录请求");
    let electricity_requests = requests
        .iter()
        .filter(|request| request.url.path().ends_with("/getReserveHKAM"))
        .count();
    assert_eq!(electricity_requests, 2);
}

#[tokio::test]
async fn expired_sdhq_session_with_expired_cas_returns_auth_required() {
    let server = MockServer::start().await;
    let base = server.uri();

    Mock::given(method("GET"))
        .and(path("/cas/login"))
        .respond_with(ResponseTemplate::new(200).set_body_string(fixture("common/login.html")))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(
            "/MobileUtilityPay/PurchaseWebService.asmx/getReserveHKAM",
        ))
        .and(query_param("AmMeter_ID", "METER-001"))
        .and(header_regex("cookie", "ASP.NET_SessionId=sdhq-old"))
        .respond_with(ResponseTemplate::new(200).set_body_string(AUTH_EXPIRED_JSON))
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    insert_cookie(&mut jar, &base, "/", "ASP.NET_SessionId", "sdhq-old");
    let mut site = sdhq::site_with(&client, &mut jar, &base, &format!("{base}/cas/login"));

    let err = sdhq::get_electricity_balance(&mut site, "METER-001")
        .await
        .expect_err("CAS 会话也已失效时应要求重新登录");
    assert_eq!(err.kind(), ErrorKind::AuthRequired);
    assert!(
        err.message().contains("sdhq 子系统登录失败"),
        "{}",
        err.message()
    );
    assert!(!err.message().contains("XML 解析失败"), "{}", err.message());
    assert!(err.hint().is_some());
}

#[tokio::test]
async fn login_failure_returns_auth_required() {
    let server = MockServer::start().await;
    let base = server.uri();
    Mock::given(method("GET"))
        .and(path("/cas/login"))
        .respond_with(ResponseTemplate::new(200).set_body_string(fixture("common/login.html")))
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    let mut site = sdhq::site_with(&client, &mut jar, &base, &format!("{base}/cas/login"));
    let err = sdhq::get_areas(&mut site).await.expect_err("应当失败");
    assert_eq!(err.kind(), ErrorKind::AuthRequired);
}

#[test]
fn electricity_without_session_is_auth_required() {
    let home = test_home();
    for args in [
        vec!["balance"],
        vec!["balance", "electricity"],
        vec!["balance", "electricity", "list"],
        vec![
            "balance",
            "electricity",
            "config",
            "--area",
            "0005",
            "--building",
            "000068",
            "--floor",
            "5",
            "--room",
            "ROOM-001",
        ],
    ] {
        let output = hust(home.path()).args(&args).output().expect("运行 hust");
        assert_eq!(output.status.code(), Some(3), "args: {args:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("错误：未登录"), "stderr: {stderr}");
    }
}

#[test]
fn electricity_subcommand_errors_when_room_config_missing() {
    let home = test_home();
    let store = FileStore::new(&home.path().join("config"));
    let jar = CookieJar::new();
    session::save(&store, &jar, None).expect("写入测试会话");

    let output = hust(home.path())
        .args(["balance", "electricity"])
        .output()
        .expect("运行 hust");
    assert_eq!(output.status.code(), Some(6));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("尚未配置电费房间"), "stderr: {stderr}");
    assert!(
        stderr.contains("hust balance electricity config"),
        "stderr: {stderr}"
    );
}

#[test]
fn electricity_config_without_args_requires_interactive_terminal() {
    let home = test_home();
    let store = FileStore::new(&home.path().join("config"));
    let jar = CookieJar::new();
    session::save(&store, &jar, None).expect("写入测试会话");

    let output = hust(home.path())
        .args(["balance", "electricity", "config"])
        .output()
        .expect("运行 hust");
    assert_eq!(output.status.code(), Some(3));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(
        stderr.contains("错误：电费配置参数不完整"),
        "stderr: {stderr}"
    );
    assert!(
        stderr.contains("--area ID --building ID --floor N --room ID"),
        "stderr: {stderr}"
    );
}

#[test]
fn electricity_help_lists_subcommands_and_flags() {
    let home = test_home();
    let output = hust(home.path())
        .args(["balance", "electricity", "--help"])
        .output()
        .expect("运行 hust");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("config"), "stdout: {stdout}");
    assert!(stdout.contains("list"), "stdout: {stdout}");

    let output = hust(home.path())
        .args(["balance", "electricity", "config", "--help"])
        .output()
        .expect("运行 hust");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    for flag in ["--area", "--building", "--floor", "--room"] {
        assert!(stdout.contains(flag), "缺少 {flag}：{stdout}");
    }
}

#[test]
fn electricity_rejects_invalid_arguments() {
    let home = test_home();
    let output = hust(home.path())
        .args([
            "balance",
            "electricity",
            "config",
            "--area",
            "0005",
            "--building",
            "000068",
            "--floor",
            "0",
            "--room",
            "ROOM-001",
        ])
        .output()
        .expect("运行 hust");
    assert_eq!(output.status.code(), Some(2));

    let output = hust(home.path())
        .args(["balance", "electricity", "list", "--floor", "0"])
        .output()
        .expect("运行 hust");
    assert_eq!(output.status.code(), Some(2));

    let output = hust(home.path())
        .args(["balance", "electricity", "list", "--building", "000068"])
        .output()
        .expect("运行 hust");
    assert_eq!(output.status.code(), Some(2));

    let output = hust(home.path())
        .args([
            "balance",
            "electricity",
            "list",
            "--area",
            "0005",
            "--floor",
            "1",
        ])
        .output()
        .expect("运行 hust");
    assert_eq!(output.status.code(), Some(2));
}
