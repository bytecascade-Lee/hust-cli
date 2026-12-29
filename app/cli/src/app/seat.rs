//! seat 命令处理

use std::path::Path;

use serde::Serialize;

use crate::cli::seat::{SeatArgs, SeatCommand};
use crate::error::AppError;
use crate::output::{Hint, HintLevel, Output, Table, Type};
use crate::providers::inqseat::{self, Building, Classroom, ClassroomStatus};
use crate::state::cookies::CookieJar;
use crate::state::http::HttpClient;

const DEFAULT_CAMPUS: &str = "主校区";

/// 可用校区
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CampusesData {
    pub campuses: Vec<String>,
}

/// 教学楼
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BuildingData {
    pub name: String,
    pub current_people: Option<u32>,
    pub seat_count: u32,
    pub free_seats: Option<u32>,
}

impl From<&Building> for BuildingData {
    fn from(building: &Building) -> Self {
        Self {
            name: building.name.clone(),
            current_people: (building.exist >= 0).then_some(building.exist as u32),
            seat_count: building.contain,
            free_seats: building.free_seats(),
        }
    }
}

/// 教学楼列表
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BuildingsData {
    pub campus: String,
    pub buildings: Vec<BuildingData>,
}

/// 教室
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ClassroomData {
    pub id: u64,
    pub name: String,
    pub floor: String,
    pub current_people: Option<u32>,
    pub seat_count: u32,
    pub free_seats: Option<u32>,
    pub status: String,
}

impl ClassroomData {
    fn new(classroom: &Classroom, now_lesson: f64) -> Self {
        Self {
            id: classroom.id,
            name: classroom.class_name.clone(),
            floor: classroom.floor.clone(),
            current_people: (classroom.exist >= 0).then_some(classroom.exist as u32),
            seat_count: classroom.contain,
            free_seats: classroom.free_seats(now_lesson),
            status: status_key(classroom.current_status(now_lesson)).to_owned(),
        }
    }
}

/// 教学楼教室状态
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BuildingStateData {
    pub building: String,
    pub now_lesson: f64,
    pub classrooms: Vec<ClassroomData>,
}

pub async fn run(args: SeatArgs, dump_dir: Option<&Path>) -> Result<Output, AppError> {
    let client = HttpClient::with_dump_dir(dump_dir)?;
    let mut jar = CookieJar::new();
    let mut site = inqseat::site(&client, &mut jar);

    if matches!(args.command, Some(SeatCommand::Campuses)) {
        let campuses = inqseat::fetch_campuses(&mut site).await?;
        let data = CampusesData { campuses };
        return Output::new(&data, &data);
    }

    if let Some(building) = args
        .building
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        let state = inqseat::fetch_building_state(&mut site, building).await?;
        let data = BuildingStateData {
            building: building.to_owned(),
            now_lesson: state.now_lesson,
            classrooms: state
                .classrooms
                .iter()
                .map(|classroom| ClassroomData::new(classroom, state.now_lesson))
                .collect(),
        };
        return Output::new(&data, &data);
    }

    let campuses = inqseat::fetch_campuses(&mut site).await?;
    if campuses.is_empty() {
        let data = CampusesData { campuses };
        return Output::new(&data, &data);
    }
    let campus = resolve_campus(args.campus.as_deref(), &campuses)?;
    let buildings = inqseat::fetch_buildings(&mut site, &campus).await?;
    let data = BuildingsData {
        campus,
        buildings: buildings.iter().map(BuildingData::from).collect(),
    };
    Output::new(&data, &data)
}

fn resolve_campus(requested: Option<&str>, campuses: &[String]) -> Result<String, AppError> {
    let requested = requested.map(str::trim).filter(|value| !value.is_empty());
    if let Some(campus) = requested {
        if campuses.iter().any(|item| item == campus) {
            return Ok(campus.to_owned());
        }
        return Err(AppError::usage(format!("未知校区：{campus}"))
            .with_hint(format!("可用校区：{}", campuses.join("、"))));
    }

    Ok(campuses
        .iter()
        .find(|campus| campus.as_str() == DEFAULT_CAMPUS)
        .or_else(|| campuses.first())
        .cloned()
        .unwrap_or_else(|| DEFAULT_CAMPUS.to_owned()))
}

impl From<&CampusesData> for Type {
    fn from(data: &CampusesData) -> Self {
        if data.campuses.is_empty() {
            return Hint::new(HintLevel::Info, "未查询到可用校区。").into();
        }

        let mut table = Table::new(
            format!("可查询校区 · 共 {} 个", data.campuses.len()),
            ["校区"],
        )
        .index(1);
        for campus in &data.campuses {
            table.push_row([campus.clone()]);
        }
        table.into()
    }
}

fn format_count(exist: Option<u32>) -> String {
    exist.map_or_else(|| "-".to_owned(), |value| value.to_string())
}

fn format_free(free: Option<u32>) -> String {
    free.map_or_else(|| "-".to_owned(), |value| value.to_string())
}

impl From<&BuildingsData> for Type {
    fn from(data: &BuildingsData) -> Self {
        if data.buildings.is_empty() {
            return Hint::new(HintLevel::Info, format!("{} 未查询到教学楼。", data.campus)).into();
        }

        let mut table = Table::new(
            format!(
                "自习座位 · {} · 共 {} 栋",
                data.campus,
                data.buildings.len()
            ),
            ["教学楼", "当前人数", "座位数", "空余座位"],
        )
        .index(1);
        for building in &data.buildings {
            table.push_row([
                building.name.clone(),
                format_count(building.current_people),
                building.seat_count.to_string(),
                format_free(building.free_seats),
            ]);
        }
        table.into()
    }
}

fn floor_label(floor: &str) -> String {
    let floor = floor.trim();
    if floor.is_empty() {
        "-".to_owned()
    } else if floor.ends_with('层') {
        floor.to_owned()
    } else {
        format!("{floor}层")
    }
}

fn current_lesson_label(now_lesson: f64) -> Option<String> {
    if !now_lesson.is_finite() || now_lesson <= 0.0 {
        return None;
    }
    if now_lesson.fract().abs() <= f64::EPSILON {
        Some(format!("当前第 {} 节", now_lesson.round() as i64))
    } else {
        Some("当前课间".to_owned())
    }
}

fn status_key(status: ClassroomStatus) -> &'static str {
    match status {
        ClassroomStatus::InClass => "in_class",
        ClassroomStatus::Free => "free",
        ClassroomStatus::Break => "break",
        ClassroomStatus::Unknown => "unknown",
    }
}

fn status_label(status: &str, has_data: bool) -> &'static str {
    match status {
        "in_class" => "有课",
        "free" => {
            if has_data {
                "无课"
            } else {
                "暂无数据"
            }
        }
        "break" => {
            if has_data {
                "课间"
            } else {
                "暂无数据"
            }
        }
        _ => "未知",
    }
}

impl From<&BuildingStateData> for Type {
    fn from(data: &BuildingStateData) -> Self {
        if data.classrooms.is_empty() {
            return Hint::new(
                HintLevel::Info,
                format!("未查询到教学楼 {} 的教室信息。", data.building),
            )
            .into();
        }

        let mut title = format!("自习座位 · {}", data.building);
        if let Some(lesson) = current_lesson_label(data.now_lesson) {
            title.push_str(&format!(" · {lesson}"));
        }
        title.push_str(&format!(" · 共 {} 间", data.classrooms.len()));

        let mut table = Table::new(
            title,
            ["教室", "楼层", "当前人数", "座位数", "空余座位", "状态"],
        )
        .index(1);
        for classroom in &data.classrooms {
            table.push_row([
                classroom.name.clone(),
                floor_label(&classroom.floor),
                format_count(classroom.current_people),
                classroom.seat_count.to_string(),
                format_free(classroom.free_seats),
                status_label(&classroom.status, classroom.current_people.is_some()).to_owned(),
            ]);
        }
        table.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::output::{Render, Theme};
    use crate::providers::inqseat::BuildingState;

    fn sample_building() -> Building {
        Building {
            name: "示例楼".to_owned(),
            exist: 10,
            contain: 100,
        }
    }

    fn sample_classroom(name: &str, exist: i32, current_state: &str) -> Classroom {
        let mut states = vec!["0".to_owned(); 12];
        states[9] = current_state.to_owned();
        Classroom {
            id: 1,
            building: "示例楼".to_owned(),
            class_name: name.to_owned(),
            floor: "2".to_owned(),
            contain: 36,
            exist,
            states,
        }
    }

    #[test]
    fn campuses_json_is_semantic_and_human_contains_table() {
        let data = CampusesData {
            campuses: vec!["主校区".to_owned(), "同济校区".to_owned()],
        };
        let output = Output::new(&data, &data).expect("构造输出");
        assert_eq!(output.data()["campuses"][0], "主校区");
        let text = output.human().human(&Theme::NoColor, 100);
        assert!(text.contains("可查询校区 · 共 2 个"), "{text}");
        assert!(text.contains("主校区"), "{text}");
        assert!(text.contains("同济校区"), "{text}");
    }

    #[test]
    fn buildings_json_is_semantic_and_human_contains_table() {
        let data = BuildingsData {
            campus: "主校区".to_owned(),
            buildings: vec![BuildingData::from(&sample_building())],
        };
        let output = Output::new(&data, &data).expect("构造输出");
        assert_eq!(output.data()["campus"], "主校区");
        assert_eq!(output.data()["buildings"][0]["name"], "示例楼");
        assert_eq!(output.data()["buildings"][0]["current_people"], 10);
        assert_eq!(output.data()["buildings"][0]["seat_count"], 100);
        assert_eq!(output.data()["buildings"][0]["free_seats"], 90);

        let text = output.human().human(&Theme::NoColor, 100);
        assert!(text.contains("自习座位 · 主校区 · 共 1 栋"), "{text}");
        assert!(text.contains("示例楼"), "{text}");
        assert!(text.contains("10"), "{text}");
        assert!(text.contains("100"), "{text}");
        assert!(text.contains("90"), "{text}");
    }

    #[test]
    fn building_state_json_is_semantic_and_human_contains_rows() {
        let state = BuildingState {
            now_lesson: 10.0,
            classrooms: vec![
                sample_classroom("101", 4, "0"),
                sample_classroom("102", 3, "1"),
            ],
        };
        let data = BuildingStateData {
            building: "示例楼".to_owned(),
            now_lesson: state.now_lesson,
            classrooms: state
                .classrooms
                .iter()
                .map(|classroom| ClassroomData::new(classroom, state.now_lesson))
                .collect(),
        };
        let output = Output::new(&data, &data).expect("构造输出");
        assert_eq!(output.data()["building"], "示例楼");
        assert_eq!(output.data()["now_lesson"], 10.0);
        assert_eq!(output.data()["classrooms"][0]["name"], "101");
        assert_eq!(output.data()["classrooms"][0]["free_seats"], 32);
        assert_eq!(output.data()["classrooms"][0]["status"], "free");
        assert!(output.data()["classrooms"][1]["free_seats"].is_null());
        assert_eq!(output.data()["classrooms"][1]["status"], "in_class");

        let text = output.human().human(&Theme::NoColor, 120);
        assert!(
            text.contains("自习座位 · 示例楼 · 当前第 10 节 · 共 2 间"),
            "{text}"
        );
        assert!(text.contains("101"), "{text}");
        assert!(text.contains("2层"), "{text}");
        assert!(text.contains("无课"), "{text}");
        assert!(text.contains("32"), "{text}");
        assert!(text.contains("有课"), "{text}");

        let class_row = text
            .lines()
            .find(|line| line.contains("102"))
            .expect("教室 102 行");
        assert!(class_row.contains("有课"), "{class_row}");
        assert!(class_row.contains('-'), "{class_row}");
    }

    #[test]
    fn break_and_unknown_data_json_and_human_are_consistent() {
        let state = BuildingState {
            now_lesson: 4.5,
            classrooms: vec![
                sample_classroom("101", 6, "0"),
                sample_classroom("102", -1, "0"),
            ],
        };
        let data = BuildingStateData {
            building: "示例楼".to_owned(),
            now_lesson: state.now_lesson,
            classrooms: state
                .classrooms
                .iter()
                .map(|classroom| ClassroomData::new(classroom, state.now_lesson))
                .collect(),
        };
        let output = Output::new(&data, &data).expect("构造输出");
        assert_eq!(
            output.data()["classrooms"][1]["current_people"],
            serde_json::Value::Null
        );
        assert!(output.data()["classrooms"][1]["free_seats"].is_null());

        let text = output.human().human(&Theme::NoColor, 120);
        assert!(text.contains("当前课间"), "{text}");
        assert!(text.contains("课间"), "{text}");
        assert!(text.contains("30"), "{text}");
        assert!(text.contains("暂无数据"), "{text}");
    }

    #[test]
    fn empty_results_keep_arrays_and_show_hints() {
        let data = CampusesData {
            campuses: Vec::new(),
        };
        let output = Output::new(&data, &data).expect("构造输出");
        assert_eq!(output.data()["campuses"], serde_json::json!([]));
        let text = output.human().human(&Theme::NoColor, 80);
        assert!(text.contains("未查询到可用校区"), "{text}");

        let data = BuildingsData {
            campus: "主校区".to_owned(),
            buildings: Vec::new(),
        };
        let output = Output::new(&data, &data).expect("构造输出");
        assert_eq!(output.data()["buildings"], serde_json::json!([]));
        let text = output.human().human(&Theme::NoColor, 80);
        assert!(text.contains("主校区 未查询到教学楼"), "{text}");

        let data = BuildingStateData {
            building: "示例楼".to_owned(),
            now_lesson: 1.0,
            classrooms: Vec::new(),
        };
        let output = Output::new(&data, &data).expect("构造输出");
        assert_eq!(output.data()["classrooms"], serde_json::json!([]));
        let text = output.human().human(&Theme::NoColor, 80);
        assert!(text.contains("未查询到教学楼 示例楼 的教室信息"), "{text}");
    }
}
