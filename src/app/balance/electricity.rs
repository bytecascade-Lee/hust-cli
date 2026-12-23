//! balance electricity 命令处理

use crate::app::balance::not_configured_error;
use crate::cli::balance::electricity::{
    ElectricityArgs, ElectricityCommand, ElectricityConfigArgs, ElectricityListArgs,
};
use crate::config::electricity::ElectricityConfig;
use crate::config::{self, app_paths};
use crate::error::AppError;
use crate::output::{Card, Hint, HintLevel, Table, Type};
use crate::providers::sdhq::{self, Building, ElectricityData};
use crate::state::cookies::CookieJar;
use crate::state::http::HttpClient;

pub async fn run(
    client: &HttpClient,
    jar: &mut CookieJar,
    args: ElectricityArgs,
) -> Result<Type, AppError> {
    match args.command {
        None => query(client, jar).await,
        Some(ElectricityCommand::Config(args)) => configure(client, jar, args).await,
        Some(ElectricityCommand::List(args)) => list(client, jar, args).await,
    }
}

async fn query(client: &HttpClient, jar: &mut CookieJar) -> Result<Type, AppError> {
    let electricity_config = load_electricity_config()?;
    let data = sdhq::get_electricity_balance(client, jar, &electricity_config.meter_id).await?;
    let mut card = Card::new("电费信息");
    for (label, value) in electricity_entries(&data, &electricity_config) {
        card.push_entry(label, value);
    }
    Ok(card.into())
}

fn load_electricity_config() -> Result<ElectricityConfig, AppError> {
    let app_config = config::load_config(app_paths::config_dir())?;
    app_config
        .balance
        .electricity
        .ok_or_else(not_configured_error)
}

async fn configure(
    client: &HttpClient,
    jar: &mut CookieJar,
    args: ElectricityConfigArgs,
) -> Result<Type, AppError> {
    let areas = sdhq::get_areas(client, jar).await?;
    let area = areas
        .into_iter()
        .find(|area| area.id == args.area)
        .ok_or_else(|| {
            AppError::usage(format!("未找到区域：{}", args.area))
                .with_hint("运行 hust balance electricity list 查看可用区域")
        })?;

    let buildings = sdhq::get_buildings(client, jar, &area.id).await?;
    let building = buildings
        .into_iter()
        .find(|building| building.id == args.building)
        .ok_or_else(|| {
            AppError::usage(format!("未找到楼栋：{}", args.building)).with_hint(format!(
                "运行 hust balance electricity list --area {} 查看可用楼栋",
                area.id
            ))
        })?;

    let rooms = sdhq::get_rooms(client, jar, &building.id, args.floor).await?;
    let room = rooms
        .into_iter()
        .find(|room| room.id == args.room)
        .ok_or_else(|| {
            AppError::usage(format!("未找到房间：{}", args.room)).with_hint(format!(
                "运行 hust balance electricity list --area {} --building {} --floor {} 查看可用房间",
                area.id, building.id, args.floor
            ))
        })?;

    let meter_info = sdhq::get_room_meter_info(client, jar, &room.id).await?;
    if meter_info.meter_id.is_empty() {
        return Err(AppError::upstream("该房间未查询到电表信息"));
    }

    let electricity = ElectricityConfig {
        area_id: area.id,
        area_name: area.name,
        building_id: building.id,
        building_name: building.name,
        floor: args.floor,
        room_id: room.id,
        room_name: room.name,
        room_addr: meter_info.room_addr,
        meter_id: meter_info.meter_id,
    };

    let config_dir = app_paths::config_dir();
    let mut app_config = config::load_config(config_dir)?;
    app_config.balance.electricity = Some(electricity.clone());
    config::save_config(config_dir, &app_config)?;

    let card = Card::new("电费配置")
        .subtitle("已保存")
        .entry(
            "区域",
            format!("{} · {}", electricity.area_name, electricity.area_id),
        )
        .entry(
            "楼栋",
            format!(
                "{} · {}",
                electricity.building_name, electricity.building_id
            ),
        )
        .entry("楼层", format!("{}F", electricity.floor))
        .entry(
            "房间",
            format!("{} · {}", electricity.room_name, electricity.room_id),
        )
        .entry("地址", electricity.room_addr.clone())
        .entry("电表", electricity.meter_id.clone());
    Ok(card.into())
}

async fn list(
    client: &HttpClient,
    jar: &mut CookieJar,
    args: ElectricityListArgs,
) -> Result<Type, AppError> {
    if args.building.is_some() && args.area.is_none() {
        return Err(AppError::usage("使用 --building 时必须同时提供 --area")
            .with_hint("运行 hust balance electricity list 查看可用区域"));
    }
    if args.floor.is_some() && (args.area.is_none() || args.building.is_none()) {
        return Err(
            AppError::usage("使用 --floor 时必须同时提供 --area 和 --building")
                .with_hint("运行 hust balance electricity list --area ID 查看可用楼栋"),
        );
    }

    let Some(area_id) = args.area else {
        let areas = sdhq::get_areas(client, jar).await?;
        if areas.is_empty() {
            return Ok(Hint::new(HintLevel::Info, "未查询到可用区域。").into());
        }
        let mut table = Table::new("可用区域", ["ID", "名称"]).index(1);
        for area in areas {
            table.push_row([area.id, area.name]);
        }
        return Ok(table.into());
    };

    let Some(building_id) = args.building else {
        let buildings = sdhq::get_buildings(client, jar, &area_id).await?;
        if buildings.is_empty() {
            return Ok(
                Hint::new(HintLevel::Info, format!("区域 {area_id} 下没有可用楼栋。")).into(),
            );
        }
        let mut table = Table::new(
            format!("楼栋列表 · 区域 {area_id}"),
            ["ID", "名称", "楼层数"],
        )
        .index(1);
        for building in buildings {
            table.push_row([
                building.id,
                building.name,
                format!("{} 层", building.stories),
            ]);
        }
        return Ok(table.into());
    };

    let Some(floor) = args.floor else {
        let buildings = sdhq::get_buildings(client, jar, &area_id).await?;
        let stories = building_stories(&buildings, &building_id).ok_or_else(|| {
            AppError::usage(format!("未找到楼栋：{building_id}")).with_hint(format!(
                "运行 hust balance electricity list --area {area_id} 查看可用楼栋"
            ))
        })?;
        let mut table = Table::new(format!("楼层列表 · 楼栋 {building_id}"), ["楼层"]).index(1);
        for floor in 1..=stories {
            table.push_row([format!("{floor}F")]);
        }
        return Ok(table.into());
    };

    let rooms = sdhq::get_rooms(client, jar, &building_id, floor).await?;
    if rooms.is_empty() {
        return Ok(Hint::new(
            HintLevel::Info,
            format!("楼栋 {building_id} {floor}F 没有可用房间。"),
        )
        .into());
    }
    let mut table = Table::new(
        format!("房间列表 · 楼栋 {building_id} {floor}F"),
        ["ID", "名称"],
    )
    .index(1);
    for room in rooms {
        table.push_row([room.id, room.name]);
    }
    Ok(table.into())
}

fn building_stories(buildings: &[Building], building_id: &str) -> Option<u32> {
    buildings
        .iter()
        .find(|building| building.id == building_id)
        .map(|building| building.stories)
}

pub fn electricity_entries(
    data: &ElectricityData,
    config: &ElectricityConfig,
) -> Vec<(String, String)> {
    let mut entries = vec![
        ("电费房间".to_owned(), config.room_addr.clone()),
        (
            "剩余电量".to_owned(),
            format!("{} {}", data.remain_power, data.unit),
        ),
        ("电表状态".to_owned(), data.state.clone()),
        (
            "抄表时间".to_owned(),
            format!("{} {}", data.read_time.date(), data.read_time.time()),
        ),
    ];
    if let Some(base_price) = data.base_price {
        entries.push(("基础电价".to_owned(), format!("{base_price} 元/度")));
    }
    entries
}
