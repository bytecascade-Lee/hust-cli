//! sdhq.hust.edu.cn 移动缴费 WebService（电费）

use std::str::FromStr;

use jiff::civil::DateTime;
use rust_decimal::Decimal;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use sm2::pke::EncryptingKey;
use sm3::{Digest, Sm3};
use url::Url;

use crate::auth::sdhq::{
    self as sdhq_auth, CAS_SERVICE_LOGIN_URL, MOBILE_USER_AGENT, SDHQ_BASE_URL,
};
use crate::common::time;
use crate::error::{AppError, ErrorKind};
use crate::state::cookies::CookieJar;
use crate::state::http::{HttpClient, HttpResponse};

const SDHQ_REFERER: &str = "http://sdhq.hust.edu.cn/MobileUtilityPay/hust/";

const SM2_PUBLIC_KEY_HEX: &str = "044c964312722be15cdfb97434ca17b5e4bd99df4fca4c2187fcac69377fc2e63a61d80fd565f4caf7cf628143da4f3afb7316648a70f829c5750e22cfcf929518";
const SIGN_SALT: &str = "Y4Pj05ynAZdYzp0wiXrTzMiANF9xfsP6Fc2Ax3hD5tc1XwyaNXjwTbAaJESD6Jap";

const GET_AREAS_PATH: &str = "/MobileUtilityPay/PurchaseWebService.asmx/getAreaInfo";
const GET_BUILDINGS_PATH: &str = "/MobileUtilityPay/PurchaseWebService.asmx/getArchitectureInfo";
const GET_ROOMS_PATH: &str = "/MobileUtilityPay/PurchaseWebService.asmx/getRoomInfo";
const GET_ROOM_METER_PATH: &str = "/MobileUtilityPay/PurchaseWebService.asmx/getRoomMeterInfo";
const GET_ELECTRICITY_PATH: &str = "/MobileUtilityPay/PurchaseWebService.asmx/getReserveHKAM";

/// 区域选项
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Area {
    pub id: String,
    pub name: String,
}

/// 楼栋选项
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Building {
    pub id: String,
    pub name: String,
    pub stories: u32,
}

/// 房间选项
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Room {
    pub id: String,
    pub name: String,
}

/// 房间与电表信息
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomMeterInfo {
    pub room_id: String,
    pub room_name: String,
    pub room_addr: String,
    pub meter_id: String,
}

/// 电费余额信息
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ElectricityData {
    pub remain_power: Decimal,
    pub unit: String,
    pub state: String,
    pub read_time: DateTime,
    pub base_price: Option<Decimal>,
}

struct AuthHeaders {
    auth_token: String,
    timestamp: String,
    signature: String,
}

fn sm3_hex(text: &str) -> String {
    let mut hasher = Sm3::new();
    hasher.update(text.as_bytes());
    hex::encode(hasher.finalize())
}

fn generate_auth_headers_at(timestamp: i64) -> Result<AuthHeaders, AppError> {
    let key_bytes = hex::decode(SM2_PUBLIC_KEY_HEX)
        .map_err(|e| AppError::other(format!("电费接口 SM2 公钥不是有效 hex：{e}")))?;
    let encrypting_key = EncryptingKey::from_sec1_bytes(&key_bytes)
        .map_err(|_| AppError::other("无法解析电费接口 SM2 公钥"))?;
    let payload = format!(r#"{{"um":"phAPI","pw":"phAPI","tm":{timestamp}}}"#);
    let mut rng = getrandom::SysRng;
    let encrypted = encrypting_key
        .encrypt(&mut rng, payload.as_bytes())
        .map_err(|_| AppError::other("电费接口请求 SM2 加密失败"))?;
    let auth_token = hex::encode(encrypted);
    let timestamp = timestamp.to_string();
    let signature = sm3_hex(&format!("{auth_token}{timestamp}{SIGN_SALT}"));

    Ok(AuthHeaders {
        auth_token,
        timestamp,
        signature,
    })
}

async fn request_text(
    client: &HttpClient,
    jar: &mut CookieJar,
    base_url: &str,
    cas_login_url: &str,
    endpoint: &str,
    params: &[(&str, &str)],
) -> Result<String, AppError> {
    if !sdhq_auth::has_session_cookie(jar, base_url) {
        sdhq_auth::login_at(client, jar, cas_login_url, base_url).await?;
    }

    match fetch_once(client, jar, base_url, endpoint, params).await {
        Ok(text) => Ok(text),
        Err(err) if err.kind() == ErrorKind::AuthRequired => {
            sdhq_auth::login_at(client, jar, cas_login_url, base_url).await?;
            fetch_once(client, jar, base_url, endpoint, params).await
        }
        Err(err) => Err(err),
    }
}

async fn fetch_once(
    client: &HttpClient,
    jar: &mut CookieJar,
    base_url: &str,
    endpoint: &str,
    params: &[(&str, &str)],
) -> Result<String, AppError> {
    let response = send_once(client, jar, base_url, endpoint, params).await?;
    if is_auth_failure(&response) {
        return Err(AppError::auth_required("sdhq 登录已失效"));
    }
    if !response.status.is_success() {
        return Err(AppError::upstream(format!(
            "电费接口 {endpoint} 返回 HTTP {}",
            response.status.as_u16()
        )));
    }
    String::from_utf8(response.body)
        .map_err(|e| AppError::upstream(format!("电费接口 {endpoint} 返回非 UTF-8 文本：{e}")))
}

async fn send_once(
    client: &HttpClient,
    jar: &mut CookieJar,
    base_url: &str,
    endpoint: &str,
    params: &[(&str, &str)],
) -> Result<HttpResponse, AppError> {
    let base = base_url.trim_end_matches('/');
    let mut url = Url::parse(&format!("{base}{endpoint}"))
        .map_err(|e| AppError::other(format!("无效的电费接口地址：{e}")))?;
    if !params.is_empty() {
        url.query_pairs_mut().extend_pairs(params);
    }
    let auth = generate_auth_headers_at(time::now().as_second())?;
    let headers = [
        ("User-Agent", MOBILE_USER_AGENT),
        ("Referer", SDHQ_REFERER),
        ("Accept", "application/json, text/plain, */*"),
        ("X-AuthToken", auth.auth_token.as_str()),
        ("X-Timestamp", auth.timestamp.as_str()),
        ("X-Signature", auth.signature.as_str()),
    ];
    client.get(&url, jar, &headers, false).await
}

fn is_auth_failure(response: &HttpResponse) -> bool {
    if matches!(response.status.as_u16(), 401 | 403) || response.status.is_redirection() {
        return true;
    }
    let prefix = response
        .body
        .iter()
        .copied()
        .skip_while(u8::is_ascii_whitespace)
        .take(32)
        .collect::<Vec<_>>();
    let prefix = String::from_utf8_lossy(&prefix).to_ascii_lowercase();
    prefix.starts_with("<!doctype") || prefix.starts_with("<html")
}

fn parse_xml<T: DeserializeOwned>(text: &str, endpoint: &str) -> Result<T, AppError> {
    quick_xml::de::from_str(text)
        .map_err(|e| AppError::upstream(format!("电费接口 {endpoint} 返回 XML 解析失败：{e}")))
}

fn parse_decimal(text: &str) -> Option<Decimal> {
    Decimal::from_str(text.trim()).ok()
}

#[derive(Debug, Deserialize)]
struct ResultInfo {
    #[serde(rename = "result")]
    result: i32,
    #[serde(rename = "msg", default)]
    msg: String,
}

fn ensure_success(endpoint: &str, result: &ResultInfo) -> Result<(), AppError> {
    if result.result == 1 {
        Ok(())
    } else {
        Err(AppError::upstream(format!(
            "电费接口 {endpoint} 返回失败：{}（result {}）",
            result.msg, result.result
        )))
    }
}

#[derive(Debug, Deserialize)]
struct AreasResponse {
    #[serde(rename = "resultInfo")]
    result_info: ResultInfo,
    #[serde(rename = "areaInfoList", default)]
    area_info_list: Option<AreaInfoList>,
}

#[derive(Debug, Deserialize)]
struct AreaInfoList {
    #[serde(rename = "areaInfo", default)]
    items: Vec<AreaItem>,
}

#[derive(Debug, Deserialize)]
struct AreaItem {
    #[serde(rename = "AreaID")]
    id: String,
    #[serde(rename = "AreaName", default)]
    name: String,
}

#[derive(Debug, Deserialize)]
struct BuildingsResponse {
    #[serde(rename = "resultInfo")]
    result_info: ResultInfo,
    #[serde(rename = "architectureInfoList", default)]
    architecture_info_list: Option<ArchitectureInfoList>,
}

#[derive(Debug, Deserialize)]
struct ArchitectureInfoList {
    #[serde(rename = "architectureInfo", default)]
    items: Vec<ArchitectureItem>,
}

#[derive(Debug, Deserialize)]
struct ArchitectureItem {
    #[serde(rename = "ArchitectureID")]
    id: String,
    #[serde(rename = "ArchitectureName", default)]
    name: String,
    #[serde(rename = "ArchitectureStorys", deserialize_with = "deserialize_u32")]
    stories: u32,
}

#[derive(Debug, Deserialize)]
struct RoomsResponse {
    #[serde(rename = "resultInfo")]
    result_info: ResultInfo,
    #[serde(rename = "roomInfoList", default)]
    room_info_list: Option<RoomInfoList>,
}

#[derive(Debug, Deserialize)]
struct RoomInfoList {
    #[serde(rename = "RoomInfo", default)]
    items: Vec<RoomItem>,
}

#[derive(Debug, Deserialize)]
struct RoomItem {
    #[serde(rename = "RoomNo")]
    id: String,
    #[serde(rename = "RoomName", default)]
    name: String,
}

#[derive(Debug, Deserialize)]
struct RoomMeterResponse {
    #[serde(rename = "resultInfo")]
    result_info: ResultInfo,
    #[serde(rename = "roomInfo", default)]
    room_info: Option<RoomInfoXml>,
    #[serde(rename = "meterList", default)]
    meter_list: Option<MeterList>,
}

#[derive(Debug, Deserialize)]
struct RoomInfoXml {
    #[serde(rename = "RoomNo", default)]
    room_no: String,
    #[serde(rename = "RoomName", default)]
    room_name: String,
    #[serde(rename = "RoomAddr", default)]
    room_addr: String,
}

#[derive(Debug, Deserialize)]
struct MeterList {
    #[serde(rename = "MeterInfo", default)]
    items: Vec<MeterItem>,
}

#[derive(Debug, Deserialize)]
struct MeterItem {
    #[serde(rename = "meterId", default)]
    meter_id: String,
}

#[derive(Debug, Deserialize)]
struct ElectricityResponse {
    #[serde(rename = "resultInfo")]
    result_info: ResultInfo,
    #[serde(rename = "remainPower", default)]
    remain_power: String,
    #[serde(default)]
    unit: String,
    #[serde(default)]
    state: String,
    #[serde(rename = "readTime", default)]
    read_time: String,
    #[serde(rename = "meterPrice", default)]
    meter_price: Option<MeterPrice>,
}

#[derive(Debug, Deserialize)]
struct MeterPrice {
    #[serde(rename = "basePrice", default)]
    base_price: String,
}

fn deserialize_u32<'de, D>(deserializer: D) -> Result<u32, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let text = String::deserialize(deserializer)?;
    text.trim()
        .parse::<u32>()
        .map_err(|_| serde::de::Error::custom(format!("无效的楼层数量：{text}")))
}

/// 查询区域列表
pub async fn get_areas(client: &HttpClient, jar: &mut CookieJar) -> Result<Vec<Area>, AppError> {
    get_areas_at(client, jar, SDHQ_BASE_URL, CAS_SERVICE_LOGIN_URL).await
}

pub async fn get_areas_at(
    client: &HttpClient,
    jar: &mut CookieJar,
    base_url: &str,
    cas_login_url: &str,
) -> Result<Vec<Area>, AppError> {
    let text = request_text(
        client,
        jar,
        base_url,
        cas_login_url,
        GET_AREAS_PATH,
        &[("areaType", "0")],
    )
    .await?;
    let response: AreasResponse = parse_xml(&text, "getAreaInfo")?;
    ensure_success("getAreaInfo", &response.result_info)?;
    Ok(response
        .area_info_list
        .unwrap_or(AreaInfoList { items: Vec::new() })
        .items
        .into_iter()
        .map(|item| Area {
            id: item.id,
            name: item.name,
        })
        .collect())
}

/// 查询区域下的楼栋
pub async fn get_buildings(
    client: &HttpClient,
    jar: &mut CookieJar,
    area_id: &str,
) -> Result<Vec<Building>, AppError> {
    get_buildings_at(client, jar, SDHQ_BASE_URL, CAS_SERVICE_LOGIN_URL, area_id).await
}

pub async fn get_buildings_at(
    client: &HttpClient,
    jar: &mut CookieJar,
    base_url: &str,
    cas_login_url: &str,
    area_id: &str,
) -> Result<Vec<Building>, AppError> {
    let text = request_text(
        client,
        jar,
        base_url,
        cas_login_url,
        GET_BUILDINGS_PATH,
        &[("Area_ID", area_id)],
    )
    .await?;
    let response: BuildingsResponse = parse_xml(&text, "getArchitectureInfo")?;
    ensure_success("getArchitectureInfo", &response.result_info)?;
    Ok(response
        .architecture_info_list
        .unwrap_or(ArchitectureInfoList { items: Vec::new() })
        .items
        .into_iter()
        .map(|item| Building {
            id: item.id,
            name: item.name,
            stories: item.stories,
        })
        .collect())
}

/// 查询楼栋某一层的房间
pub async fn get_rooms(
    client: &HttpClient,
    jar: &mut CookieJar,
    building_id: &str,
    floor: u32,
) -> Result<Vec<Room>, AppError> {
    get_rooms_at(
        client,
        jar,
        SDHQ_BASE_URL,
        CAS_SERVICE_LOGIN_URL,
        building_id,
        floor,
    )
    .await
}

pub async fn get_rooms_at(
    client: &HttpClient,
    jar: &mut CookieJar,
    base_url: &str,
    cas_login_url: &str,
    building_id: &str,
    floor: u32,
) -> Result<Vec<Room>, AppError> {
    let floor_text = floor.to_string();
    let text = request_text(
        client,
        jar,
        base_url,
        cas_login_url,
        GET_ROOMS_PATH,
        &[
            ("Architecture_ID", building_id),
            ("Floor", floor_text.as_str()),
        ],
    )
    .await?;
    let response: RoomsResponse = parse_xml(&text, "getRoomInfo")?;
    ensure_success("getRoomInfo", &response.result_info)?;
    Ok(response
        .room_info_list
        .unwrap_or(RoomInfoList { items: Vec::new() })
        .items
        .into_iter()
        .map(|item| Room {
            id: item.id,
            name: item.name,
        })
        .collect())
}

/// 查询房间对应电表
pub async fn get_room_meter_info(
    client: &HttpClient,
    jar: &mut CookieJar,
    room_id: &str,
) -> Result<RoomMeterInfo, AppError> {
    get_room_meter_info_at(client, jar, SDHQ_BASE_URL, CAS_SERVICE_LOGIN_URL, room_id).await
}

pub async fn get_room_meter_info_at(
    client: &HttpClient,
    jar: &mut CookieJar,
    base_url: &str,
    cas_login_url: &str,
    room_id: &str,
) -> Result<RoomMeterInfo, AppError> {
    let text = request_text(
        client,
        jar,
        base_url,
        cas_login_url,
        GET_ROOM_METER_PATH,
        &[("Room_ID", room_id)],
    )
    .await?;
    let response: RoomMeterResponse = parse_xml(&text, "getRoomMeterInfo")?;
    ensure_success("getRoomMeterInfo", &response.result_info)?;
    let room_info = response
        .room_info
        .ok_or_else(|| AppError::upstream("电费接口 getRoomMeterInfo 缺少 roomInfo"))?;
    let meter_id = response
        .meter_list
        .and_then(|list| list.items.into_iter().next())
        .map(|item| item.meter_id)
        .unwrap_or_default();
    Ok(RoomMeterInfo {
        room_id: room_info.room_no,
        room_name: room_info.room_name,
        room_addr: room_info.room_addr,
        meter_id,
    })
}

/// 查询电表剩余电量
pub async fn get_electricity_balance(
    client: &HttpClient,
    jar: &mut CookieJar,
    meter_id: &str,
) -> Result<ElectricityData, AppError> {
    get_electricity_balance_at(client, jar, SDHQ_BASE_URL, CAS_SERVICE_LOGIN_URL, meter_id).await
}

pub async fn get_electricity_balance_at(
    client: &HttpClient,
    jar: &mut CookieJar,
    base_url: &str,
    cas_login_url: &str,
    meter_id: &str,
) -> Result<ElectricityData, AppError> {
    let text = request_text(
        client,
        jar,
        base_url,
        cas_login_url,
        GET_ELECTRICITY_PATH,
        &[("AmMeter_ID", meter_id)],
    )
    .await?;
    let response: ElectricityResponse = parse_xml(&text, "getReserveHKAM")?;
    ensure_success("getReserveHKAM", &response.result_info)?;
    let remain_power = parse_decimal(&response.remain_power).ok_or_else(|| {
        AppError::upstream(format!(
            "电费接口 getReserveHKAM 返回的剩余电量无效：{}",
            response.remain_power
        ))
    })?;
    let base_price = response
        .meter_price
        .and_then(|price| parse_decimal(&price.base_price));
    let read_time = time::parse_datetime(&response.read_time).map_err(|e| {
        AppError::upstream(format!(
            "电费接口 getReserveHKAM 返回的抄表时间无效 `{}`：{e}",
            response.read_time
        ))
    })?;
    Ok(ElectricityData {
        remain_power,
        unit: response.unit,
        state: response.state,
        read_time,
        base_price,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generates_auth_headers_with_expected_shape() {
        let headers = generate_auth_headers_at(1_700_000_000).expect("生成签名头");
        assert!(
            headers.auth_token.starts_with("04"),
            "SM2 密文缺少未压缩点前缀"
        );
        assert_eq!(headers.timestamp, "1700000000");
        assert_eq!(headers.signature.len(), 64);
        let expected = sm3_hex(&format!(
            "{}{}{}",
            headers.auth_token, headers.timestamp, SIGN_SALT
        ));
        assert_eq!(headers.signature, expected);
    }

    #[test]
    fn parses_decimal_values() {
        assert_eq!(parse_decimal(" 12.50 "), Some(Decimal::new(1250, 2)));
        assert_eq!(parse_decimal(""), None);
    }
}
