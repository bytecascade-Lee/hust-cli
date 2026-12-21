use assert_cmd::Command;
use hust_cli_rs::auth::session;
use hust_cli_rs::auth::store::file::FileStore;
use hust_cli_rs::error::ErrorKind;
use hust_cli_rs::providers::sdhq::{
    get_areas_at, get_buildings_at, get_electricity_balance_at, get_room_meter_info_at,
    get_rooms_at,
};
use hust_cli_rs::state::cookies::CookieJar;
use hust_cli_rs::state::http::HttpClient;
use std::str::FromStr;
use tempfile::tempdir;
use wiremock::matchers::{method, path, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

const AREAS_XML: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<root>
  <resultInfo><result>1</result><msg>成功</msg></resultInfo>
  <areaInfoList>
    <areaInfo><AreaID>0005</AreaID><AreaName>测试公寓</AreaName></areaInfo>
  </areaInfoList>
</root>"#;

const BUILDINGS_XML: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<root>
  <resultInfo><result>1</result><msg>成功</msg></resultInfo>
  <architectureInfoList>
    <architectureInfo>
      <ArchitectureID>000068</ArchitectureID>
      <ArchitectureName>测试楼栋</ArchitectureName>
      <ArchitectureStorys>6</ArchitectureStorys>
    </architectureInfo>
  </architectureInfoList>
</root>"#;

const ROOMS_XML: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<root>
  <resultInfo><result>1</result><msg>成功</msg></resultInfo>
  <roomInfoList>
    <RoomInfo><RoomNo>ROOM-001</RoomNo><RoomName>501</RoomName></RoomInfo>
  </roomInfoList>
</root>"#;

const ROOM_METER_XML: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<root>
  <resultInfo><result>1</result><msg>成功</msg></resultInfo>
  <roomInfo>
    <RoomNo>ROOM-001</RoomNo>
    <RoomName>501</RoomName>
    <RoomAddr>测试公寓·测试楼栋·5层·501</RoomAddr>
  </roomInfo>
  <meterList>
    <MeterInfo><meterId>METER-001</meterId></MeterInfo>
  </meterList>
</root>"#;

const ELECTRICITY_XML: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<root>
  <resultInfo><result>1</result><msg>成功</msg></resultInfo>
  <remainPower>12.34</remainPower>
  <unit>度</unit>
  <state>电表--在线</state>
  <readTime>2026-12-20 07:13:13</readTime>
  <meterPrice><basePrice>0.5800</basePrice></meterPrice>
</root>"#;

const ERROR_XML: &str = r#"<?xml version="1.0" encoding="utf-8"?>
<root>
  <resultInfo><result>0</result><msg>测试错误</msg></resultInfo>
</root>"#;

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
                .set_body_string("<html>ok</html>"),
        )
        .mount(server)
        .await;
}

fn hust(home: &std::path::Path) -> Command {
    let mut cmd = Command::cargo_bin("hust").expect("hust 二进制");
    cmd.env("HUST_CLI_HOME", home)
        .env_remove("HUST_CLI_CREDENTIAL_STORE");
    cmd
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
        .respond_with(ResponseTemplate::new(200).set_body_string(AREAS_XML))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(
            "/MobileUtilityPay/PurchaseWebService.asmx/getArchitectureInfo",
        ))
        .and(query_param("Area_ID", "0005"))
        .respond_with(ResponseTemplate::new(200).set_body_string(BUILDINGS_XML))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(
            "/MobileUtilityPay/PurchaseWebService.asmx/getRoomInfo",
        ))
        .and(query_param("Architecture_ID", "000068"))
        .and(query_param("Floor", "5"))
        .respond_with(ResponseTemplate::new(200).set_body_string(ROOMS_XML))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(
            "/MobileUtilityPay/PurchaseWebService.asmx/getRoomMeterInfo",
        ))
        .and(query_param("Room_ID", "ROOM-001"))
        .respond_with(ResponseTemplate::new(200).set_body_string(ROOM_METER_XML))
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path(
            "/MobileUtilityPay/PurchaseWebService.asmx/getReserveHKAM",
        ))
        .and(query_param("AmMeter_ID", "METER-001"))
        .respond_with(ResponseTemplate::new(200).set_body_string(ELECTRICITY_XML))
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    let cas_login_url = format!("{base}/cas/login");

    let areas = get_areas_at(&client, &mut jar, &base, &cas_login_url)
        .await
        .expect("查询区域");
    assert_eq!(areas.len(), 1);
    assert_eq!(areas[0].id, "0005");
    assert_eq!(areas[0].name, "测试公寓");

    let buildings = get_buildings_at(&client, &mut jar, &base, &cas_login_url, "0005")
        .await
        .expect("查询楼栋");
    assert_eq!(buildings.len(), 1);
    assert_eq!(buildings[0].id, "000068");
    assert_eq!(buildings[0].stories, 6);

    let rooms = get_rooms_at(&client, &mut jar, &base, &cas_login_url, "000068", 5)
        .await
        .expect("查询房间");
    assert_eq!(rooms.len(), 1);
    assert_eq!(rooms[0].id, "ROOM-001");
    assert_eq!(rooms[0].name, "501");

    let meter = get_room_meter_info_at(&client, &mut jar, &base, &cas_login_url, "ROOM-001")
        .await
        .expect("查询电表");
    assert_eq!(meter.room_addr, "测试公寓·测试楼栋·5层·501");
    assert_eq!(meter.meter_id, "METER-001");

    let data = get_electricity_balance_at(&client, &mut jar, &base, &cas_login_url, "METER-001")
        .await
        .expect("查询电费");
    assert_eq!(
        data.remain_power,
        rust_decimal::Decimal::from_str("12.34").unwrap()
    );
    assert_eq!(data.unit, "度");
    assert_eq!(data.state, "电表--在线");
    assert_eq!(data.read_time.date().to_string(), "2026-12-20");
    assert_eq!(data.read_time.time().to_string(), "07:13:13");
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
        .respond_with(ResponseTemplate::new(200).set_body_string(ERROR_XML))
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    let err = get_areas_at(&client, &mut jar, &base, &format!("{base}/cas/login"))
        .await
        .expect_err("应当失败");
    assert_eq!(err.kind(), ErrorKind::Upstream);
    assert!(err.message().contains("测试错误"), "{}", err.message());
}

#[tokio::test]
async fn login_failure_returns_auth_required() {
    let server = MockServer::start().await;
    let base = server.uri();
    Mock::given(method("GET"))
        .and(path("/cas/login"))
        .respond_with(ResponseTemplate::new(200).set_body_string("<html>login</html>"))
        .mount(&server)
        .await;

    let client = HttpClient::new().expect("构建 HTTP 客户端");
    let mut jar = CookieJar::new();
    let err = get_areas_at(&client, &mut jar, &base, &format!("{base}/cas/login"))
        .await
        .expect_err("应当失败");
    assert_eq!(err.kind(), ErrorKind::AuthRequired);
}

#[test]
fn electricity_without_session_is_auth_required() {
    let home = tempdir().expect("创建临时目录");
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
fn electricity_uses_configured_room_or_errors_when_missing() {
    let home = tempdir().expect("创建临时目录");
    let store = FileStore::new(home.path());
    let jar = CookieJar::new();
    session::save(&store, &jar, None).expect("写入测试会话");

    for args in [vec!["balance", "electricity"], vec!["balance"]] {
        let output = hust(home.path()).args(&args).output().expect("运行 hust");
        assert_eq!(output.status.code(), Some(6), "args: {args:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("尚未配置电费房间"), "stderr: {stderr}");
        assert!(
            stderr.contains("hust balance electricity config"),
            "stderr: {stderr}"
        );
    }
}

#[test]
fn electricity_help_lists_subcommands_and_flags() {
    let home = tempdir().expect("创建临时目录");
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
    let home = tempdir().expect("创建临时目录");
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
}
