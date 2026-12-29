//! free-room 命令处理

use std::path::Path;

use serde::Serialize;

use crate::app::session::Session;
use crate::cli::free_room::{FreeRoomArgs, FreeRoomCommand};
use crate::common::time;
use crate::error::AppError;
use crate::output::{Hint, HintLevel, Output, Table, Type};
use crate::providers::mhub;
use crate::providers::mhub::free_room::{self, Building, FreeRoom};

/// 楼栋
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BuildingData {
    pub code: String,
    pub name: String,
    pub campus_code: Option<String>,
    pub campus_name: String,
}

impl From<&Building> for BuildingData {
    fn from(building: &Building) -> Self {
        Self {
            code: building.code.clone(),
            name: building.name.clone(),
            campus_code: building.campus_code.clone(),
            campus_name: building.campus_name(),
        }
    }
}

/// 楼栋列表
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BuildingsData {
    pub buildings: Vec<BuildingData>,
}

/// 空闲教室
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FreeRoomData {
    pub code: String,
    pub name: String,
    pub floor: Option<u32>,
    pub capacity: Option<u32>,
    pub building_code: Option<String>,
}

impl From<&FreeRoom> for FreeRoomData {
    fn from(room: &FreeRoom) -> Self {
        Self {
            code: room.code.clone(),
            name: room.name.clone(),
            floor: room.floor,
            capacity: room.capacity,
            building_code: room.building_code.clone(),
        }
    }
}

/// 空闲教室列表
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FreeRoomsData {
    pub date: String,
    pub building: String,
    pub start_period: u8,
    pub end_period: u8,
    pub rooms: Vec<FreeRoomData>,
}

pub async fn run(args: FreeRoomArgs, dump_dir: Option<&Path>) -> Result<Output, AppError> {
    let mut session = Session::open(dump_dir)?;

    let FreeRoomArgs {
        building,
        date,
        start,
        end,
        command,
    } = args;

    let output = match command {
        Some(FreeRoomCommand::Buildings) => {
            let mut site = mhub::site(&session.http, &mut session.cookies);
            let buildings = free_room::fetch_buildings(&mut site).await?;
            let data = BuildingsData {
                buildings: buildings.iter().map(BuildingData::from).collect(),
            };
            Output::new(&data, &data)?
        }
        None => {
            let building = building
                .filter(|code| !code.trim().is_empty())
                .ok_or_else(|| {
                    AppError::usage("缺少楼栋编号")
                        .with_hint("运行 hust free-room buildings 查看楼栋编号")
                })?;
            let date = date.unwrap_or_else(time::today);
            let start = start.unwrap_or(1);
            let end = end.unwrap_or(12);
            if start >= end {
                return Err(AppError::usage(format!(
                    "起始节次必须小于结束节次：{start}-{end}"
                )));
            }
            let mut site = mhub::site_kxjs(&session.http, &mut session.cookies);
            let rooms = free_room::fetch_free_rooms(&mut site, date, &building, start, end).await?;
            let data = FreeRoomsData {
                date: date.to_string(),
                building,
                start_period: start,
                end_period: end,
                rooms: rooms.iter().map(FreeRoomData::from).collect(),
            };
            Output::new(&data, &data)?
        }
    };

    session.finish()?;
    Ok(output)
}

impl From<&BuildingsData> for Type {
    fn from(data: &BuildingsData) -> Self {
        if data.buildings.is_empty() {
            return Hint::new(HintLevel::Info, "未查询到可查询楼栋。").into();
        }

        let mut table = Table::new(
            format!("可查询楼栋 · 共 {} 栋", data.buildings.len()),
            ["编号", "名称", "校区"],
        )
        .index(1);
        for building in &data.buildings {
            table.push_row([
                building.code.clone(),
                building.name.clone(),
                building.campus_name.clone(),
            ]);
        }
        table.into()
    }
}

impl From<&FreeRoomsData> for Type {
    fn from(data: &FreeRoomsData) -> Self {
        if data.rooms.is_empty() {
            return Hint::new(
                HintLevel::Info,
                format!(
                    "{} 第 {}-{} 节未查询到空闲教室。",
                    data.date, data.start_period, data.end_period
                ),
            )
            .into();
        }

        let mut table = Table::new(
            format!(
                "空闲教室 · {} · {} · 第 {}-{} 节 · 共 {} 间",
                data.building,
                data.date,
                data.start_period,
                data.end_period,
                data.rooms.len()
            ),
            ["教室", "房间号", "楼层", "容量"],
        )
        .index(1);
        for room in &data.rooms {
            let floor = room
                .floor
                .map(|floor| format!("{floor}层"))
                .unwrap_or_else(|| "-".to_owned());
            let capacity = room
                .capacity
                .map(|capacity| format!("{capacity}人"))
                .unwrap_or_else(|| "-".to_owned());
            table.push_row([room.name.clone(), room.code.clone(), floor, capacity]);
        }
        table.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::output::{Render, Theme};

    fn sample_building() -> Building {
        Building {
            code: "D091".to_owned(),
            name: "东九楼A".to_owned(),
            campus_code: Some("1".to_owned()),
        }
    }

    fn sample_room() -> FreeRoom {
        FreeRoom {
            code: "D09102001".to_owned(),
            name: "A201教室".to_owned(),
            floor: Some(2),
            capacity: Some(36),
            building_code: Some("D091".to_owned()),
        }
    }

    #[test]
    fn buildings_json_is_semantic_and_human_contains_table() {
        let data = BuildingsData {
            buildings: vec![BuildingData::from(&sample_building())],
        };
        let output = Output::new(&data, &data).expect("构造输出");

        assert_eq!(output.data()["buildings"][0]["code"], "D091");
        assert_eq!(output.data()["buildings"][0]["name"], "东九楼A");
        assert_eq!(output.data()["buildings"][0]["campus_code"], "1");
        assert_eq!(output.data()["buildings"][0]["campus_name"], "主校区");

        let text = output.human().human(&Theme::NoColor, 100);
        assert!(text.contains("可查询楼栋 · 共 1 栋"), "{text}");
        assert!(text.contains("D091"), "{text}");
        assert!(text.contains("东九楼A"), "{text}");
        assert!(text.contains("主校区"), "{text}");
    }

    #[test]
    fn free_rooms_json_is_semantic_and_human_contains_table() {
        let data = FreeRoomsData {
            date: "2001-12-27".to_owned(),
            building: "D091".to_owned(),
            start_period: 1,
            end_period: 2,
            rooms: vec![FreeRoomData::from(&sample_room())],
        };
        let output = Output::new(&data, &data).expect("构造输出");

        assert_eq!(output.data()["date"], "2001-12-27");
        assert_eq!(output.data()["building"], "D091");
        assert_eq!(output.data()["start_period"], 1);
        assert_eq!(output.data()["end_period"], 2);
        assert_eq!(output.data()["rooms"][0]["name"], "A201教室");
        assert_eq!(output.data()["rooms"][0]["floor"], 2);
        assert_eq!(output.data()["rooms"][0]["capacity"], 36);

        let text = output.human().human(&Theme::NoColor, 120);
        assert!(
            text.contains("空闲教室 · D091 · 2001-12-27 · 第 1-2 节 · 共 1 间"),
            "{text}"
        );
        assert!(text.contains("A201教室"), "{text}");
        assert!(text.contains("D09102001"), "{text}");
        assert!(text.contains("2层"), "{text}");
        assert!(text.contains("36人"), "{text}");
    }

    #[test]
    fn empty_free_rooms_keep_array_and_show_hint() {
        let data = FreeRoomsData {
            date: "2001-12-27".to_owned(),
            building: "D091".to_owned(),
            start_period: 1,
            end_period: 2,
            rooms: Vec::new(),
        };
        let output = Output::new(&data, &data).expect("构造输出");
        assert_eq!(output.data()["rooms"], serde_json::json!([]));
        let text = output.human().human(&Theme::NoColor, 100);
        assert!(
            text.contains("2001-12-27 第 1-2 节未查询到空闲教室。"),
            "{text}"
        );
    }
}
