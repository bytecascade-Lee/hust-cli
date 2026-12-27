//! free-room 命令处理

use std::path::Path;

use jiff::civil::Date;

use crate::app::open_store;
use crate::auth::{session, store};
use crate::cli::free_room::{FreeRoomArgs, FreeRoomCommand};
use crate::common::time;
use crate::error::AppError;
use crate::output::{Hint, HintLevel, Table, Type};
use crate::providers::mhub;
use crate::providers::mhub::free_room::{self, Building, FreeRoom};
use crate::state::http::HttpClient;

pub async fn run(args: FreeRoomArgs, dump_dir: Option<&Path>) -> Result<Type, AppError> {
    let credential_store = open_store();

    let Some(saved) = session::load(&credential_store).map_err(store::to_app_error)? else {
        return Err(AppError::auth_required("未登录").with_hint("运行 hust auth login"));
    };
    let original_cookies = saved.cookies.clone();
    let mut jar = saved.cookies;
    let client = HttpClient::with_dump_dir(dump_dir)?;

    let FreeRoomArgs {
        building,
        date,
        start,
        end,
        command,
    } = args;

    let output = match command {
        Some(FreeRoomCommand::Buildings) => {
            let mut site = mhub::site(&client, &mut jar);
            let buildings = free_room::fetch_buildings(&mut site).await?;
            buildings_table(&buildings)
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
            let mut site = mhub::site_kxjs(&client, &mut jar);
            let rooms = free_room::fetch_free_rooms(&mut site, date, &building, start, end).await?;
            free_rooms_table(&rooms, date, &building, start, end)
        }
    };

    if jar != original_cookies {
        session::update_cookies(&credential_store, &jar).map_err(store::to_app_error)?;
    }

    Ok(output)
}

fn buildings_table(buildings: &[Building]) -> Type {
    if buildings.is_empty() {
        return Hint::new(HintLevel::Info, "未查询到可查询楼栋。").into();
    }

    let mut table = Table::new(
        format!("可查询楼栋 · 共 {} 栋", buildings.len()),
        ["编号", "名称", "校区"],
    )
    .index(1);
    for building in buildings {
        table.push_row([
            building.code.clone(),
            building.name.clone(),
            building.campus_name(),
        ]);
    }
    table.into()
}

fn free_rooms_table(
    rooms: &[FreeRoom],
    date: Date,
    building: &str,
    start_period: u8,
    end_period: u8,
) -> Type {
    if rooms.is_empty() {
        return Hint::new(
            HintLevel::Info,
            format!("{date} 第 {start_period}-{end_period} 节未查询到空闲教室。"),
        )
        .into();
    }

    let mut table = Table::new(
        format!(
            "空闲教室 · {building} · {date} · 第 {start_period}-{end_period} 节 · 共 {} 间",
            rooms.len()
        ),
        ["教室", "房间号", "楼层", "容量"],
    )
    .index(1);
    for room in rooms {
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
    fn formats_buildings_table() {
        let text = buildings_table(&[sample_building()]).human(&Theme::NoColor, 100);
        assert!(text.contains("可查询楼栋 · 共 1 栋"), "{text}");
        assert!(text.contains("D091"), "{text}");
        assert!(text.contains("东九楼A"), "{text}");
        assert!(text.contains("主校区"), "{text}");
    }

    #[test]
    fn formats_free_rooms_table() {
        let date = Date::new(2026, 12, 27).expect("构造日期");
        let text =
            free_rooms_table(&[sample_room()], date, "D091", 1, 2).human(&Theme::NoColor, 100);
        assert!(
            text.contains("空闲教室 · D091 · 2026-12-27 · 第 1-2 节 · 共 1 间"),
            "{text}"
        );
        assert!(text.contains("A201教室"), "{text}");
        assert!(text.contains("D09102001"), "{text}");
        assert!(text.contains("2层"), "{text}");
        assert!(text.contains("36人"), "{text}");
    }

    #[test]
    fn formats_empty_free_rooms_as_hint() {
        let date = Date::new(2026, 12, 27).expect("构造日期");
        let text = free_rooms_table(&[], date, "D091", 1, 2).human(&Theme::NoColor, 100);
        assert!(
            text.contains("2026-12-27 第 1-2 节未查询到空闲教室。"),
            "{text}"
        );
    }
}
