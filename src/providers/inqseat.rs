//! 自习座位接口（inqseat.mhub.hust.edu.cn）
//!
//! 该服务无需登录，接口直接返回 JSON。`exist` 为当前人数，`contain` 为座位数；
//! `states` 每项对应一个节次，`"1"` 表示有课，`"0"` 表示无课。

use serde::Deserialize;
use serde::de::DeserializeOwned;

use crate::error::AppError;
use crate::providers::site::{AuthFailurePolicy, SiteAuth, SiteClient, SiteSpec};
use crate::state::cookies::CookieJar;
use crate::state::http::HttpClient;

pub const BASE_URL: &str = "http://inqseat.mhub.hust.edu.cn";

/// 创建 inqseat 站点客户端（无需认证）
pub fn site<'a>(client: &'a HttpClient, jar: &'a mut CookieJar) -> SiteClient<'a> {
    site_with(client, jar, BASE_URL)
}

/// 创建指定地址的 inqseat 站点客户端，供测试与自定义入口使用
pub fn site_with<'a>(
    client: &'a HttpClient,
    jar: &'a mut CookieJar,
    base_url: &str,
) -> SiteClient<'a> {
    SiteClient::new(
        client,
        jar,
        SiteSpec::new(
            "inqseat",
            base_url,
            "",
            SiteAuth::None,
            AuthFailurePolicy::HTML_NOT_AUTH,
        ),
    )
}

const CAMPUS_PATH: &str = "/student-api/v1/mobile/campus";
const HOME_PATH: &str = "/student-api/v1/mobile/home";
const BUILDING_STATE_PATH: &str = "/student-api/v1/mobile/building/state";

const ACCEPT: &str = "application/json, text/plain, */*";

/// 教学楼当前人数与座位总览
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Building {
    #[serde(rename = "building")]
    pub name: String,

    /// 当前人数；`-1` 表示暂无数据
    pub exist: i32,

    /// 座位数
    pub contain: u32,
}

impl Building {
    /// 空余座位数；无人数数据时返回 `None`
    pub fn free_seats(&self) -> Option<u32> {
        if self.exist < 0 {
            return None;
        }
        Some(self.contain.saturating_sub(self.exist as u32))
    }
}

/// 当前节次的教室状态
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClassroomStatus {
    /// 当前节次有课
    InClass,
    /// 当前节次无课
    Free,
    /// 课间
    Break,
    /// 缺少当前节次信息
    Unknown,
}

/// 单间教室的实时数据
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Classroom {
    #[serde(default)]
    pub id: u64,

    #[serde(default)]
    pub building: String,

    /// 教室名称（如 `109`）
    #[serde(default)]
    pub class_name: String,

    /// 所在楼层（接口返回字符串）
    #[serde(default)]
    pub floor: String,

    /// 座位数
    pub contain: u32,

    /// 当前人数；`-1` 表示暂无数据
    pub exist: i32,

    /// 12 个节次是否有课，`"1"` 为有课，`"0"` 为无课
    #[serde(default)]
    pub states: Vec<String>,
}

impl Classroom {
    /// 根据 `nowLesson` 和节次安排判断当前状态
    pub fn current_status(&self, now_lesson: f64) -> ClassroomStatus {
        if !now_lesson.is_finite() || now_lesson <= 0.0 {
            return ClassroomStatus::Unknown;
        }
        if now_lesson.fract().abs() > f64::EPSILON {
            return ClassroomStatus::Break;
        }
        let period = now_lesson.round() as usize;
        if period == 0 || period > self.states.len() {
            return ClassroomStatus::Unknown;
        }
        match self.states[period - 1].as_str() {
            "1" => ClassroomStatus::InClass,
            "0" => ClassroomStatus::Free,
            _ => ClassroomStatus::Unknown,
        }
    }

    /// 当前可用空余座位；有课或人数未知时返回 `None`
    pub fn free_seats(&self, now_lesson: f64) -> Option<u32> {
        match self.current_status(now_lesson) {
            ClassroomStatus::Free | ClassroomStatus::Break if self.exist >= 0 => {
                Some(self.contain.saturating_sub(self.exist as u32))
            }
            _ => None,
        }
    }
}

/// 一栋教学楼当前的教室明细
#[derive(Debug, Clone, PartialEq)]
pub struct BuildingState {
    /// 当前节次，可能为小数（如 `4.5` 表示课间）
    pub now_lesson: f64,

    pub classrooms: Vec<Classroom>,
}

#[derive(Debug, Deserialize)]
struct ApiResponse<T> {
    code: i64,

    #[serde(default)]
    msg: Option<String>,

    data: Option<T>,
}

#[derive(Debug, Deserialize)]
struct HomeData {
    #[serde(default)]
    result: Vec<Building>,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct BuildingStateData {
    #[serde(default)]
    now_lesson: Option<f64>,

    #[serde(default)]
    classroom_data: Vec<Classroom>,
}

/// 查询全部校区
pub async fn fetch_campuses(site: &mut SiteClient<'_>) -> Result<Vec<String>, AppError> {
    fetch_json(site, CAMPUS_PATH, &[]).await
}

/// 查询指定校区的教学楼总览
pub async fn fetch_buildings(
    site: &mut SiteClient<'_>,
    campus: &str,
) -> Result<Vec<Building>, AppError> {
    let data: HomeData = fetch_json(site, HOME_PATH, &[("campus", campus)]).await?;
    Ok(data.result)
}

/// 查询指定教学楼各教室的实时状态
pub async fn fetch_building_state(
    site: &mut SiteClient<'_>,
    building: &str,
) -> Result<BuildingState, AppError> {
    let data: BuildingStateData =
        fetch_json(site, BUILDING_STATE_PATH, &[("name", building)]).await?;
    Ok(BuildingState {
        now_lesson: data.now_lesson.unwrap_or(0.0),
        classrooms: data.classroom_data,
    })
}

async fn fetch_json<T: DeserializeOwned>(
    site: &mut SiteClient<'_>,
    path: &str,
    query: &[(&str, &str)],
) -> Result<T, AppError> {
    let envelope: ApiResponse<T> = site.get_json(path, query, &[("Accept", ACCEPT)]).await?;
    if envelope.code != 0 {
        let message = envelope
            .msg
            .as_deref()
            .filter(|text| !text.is_empty())
            .unwrap_or("未知错误");
        return Err(AppError::upstream(format!(
            "inqseat 接口 {path} 返回业务错误（code {}）：{message}",
            envelope.code
        )));
    }
    envelope
        .data
        .ok_or_else(|| AppError::upstream(format!("inqseat 接口 {path} 响应缺少 data 字段")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn classroom(states: &[&str], exist: i32) -> Classroom {
        Classroom {
            id: 1,
            building: "示例楼".to_owned(),
            class_name: "101".to_owned(),
            floor: "1".to_owned(),
            contain: 36,
            exist,
            states: states.iter().map(|value| (*value).to_owned()).collect(),
        }
    }

    #[test]
    fn determines_current_status_from_states() {
        let mut states = vec!["0"; 12];
        states[9] = "1";
        let room = classroom(&states, 3);

        assert_eq!(room.current_status(10.0), ClassroomStatus::InClass);
        assert_eq!(room.current_status(4.5), ClassroomStatus::Break);
        assert_eq!(room.current_status(0.0), ClassroomStatus::Unknown);
        assert_eq!(room.current_status(13.0), ClassroomStatus::Unknown);
        assert_eq!(room.free_seats(10.0), None);
        assert_eq!(room.free_seats(4.5), Some(33));
    }

    #[test]
    fn computes_free_seats_for_free_period() {
        let room = classroom(&["0"; 12], 5);
        assert_eq!(room.current_status(1.0), ClassroomStatus::Free);
        assert_eq!(room.free_seats(1.0), Some(31));

        let unknown = classroom(&["0"; 12], -1);
        assert_eq!(unknown.free_seats(1.0), None);
        assert_eq!(unknown.current_status(1.0), ClassroomStatus::Free);
    }

    #[test]
    fn building_free_seats_respects_unknown_exist() {
        let normal = Building {
            name: "示例楼".to_owned(),
            exist: 10,
            contain: 100,
        };
        assert_eq!(normal.free_seats(), Some(90));
        let unknown = Building {
            name: "示例楼".to_owned(),
            exist: -1,
            contain: 100,
        };
        assert_eq!(unknown.free_seats(), None);
    }
}
