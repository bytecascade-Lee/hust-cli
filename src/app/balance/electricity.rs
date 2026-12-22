//! balance electricity 命令处理

use crate::app::balance::not_configured_error;
use crate::cli::balance::electricity::{
    ElectricityArgs, ElectricityCommand, ElectricityConfigArgs, ElectricityListArgs,
};
use crate::config::electricity::ElectricityConfig;
use crate::config::{self, Config};
use crate::error::AppError;
use crate::providers::sdhq::{self, Building, ElectricityData};
use crate::state::cookies::CookieJar;
use crate::state::http::HttpClient;

pub async fn run(
    client: &HttpClient,
    jar: &mut CookieJar,
    config: &Config,
    args: ElectricityArgs,
) -> Result<String, AppError> {
    match args.command {
        None => query(client, jar, config).await,
        Some(ElectricityCommand::Config(args)) => configure(client, jar, config, args).await,
        Some(ElectricityCommand::List(args)) => list(client, jar, args).await,
    }
}

async fn query(
    client: &HttpClient,
    jar: &mut CookieJar,
    config: &Config,
) -> Result<String, AppError> {
    let electricity_config = load_electricity_config(config)?;
    let data = sdhq::get_electricity_balance(client, jar, &electricity_config.meter_id).await?;
    Ok(format_electricity(&data, &electricity_config))
}

fn load_electricity_config(config: &Config) -> Result<ElectricityConfig, AppError> {
    let app_config = config::load_config(&config.config_dir)?;
    app_config
        .balance
        .electricity
        .ok_or_else(not_configured_error)
}

async fn configure(
    client: &HttpClient,
    jar: &mut CookieJar,
    config: &Config,
    args: ElectricityConfigArgs,
) -> Result<String, AppError> {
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

    let mut app_config = config::load_config(&config.config_dir)?;
    app_config.balance.electricity = Some(electricity.clone());
    config::save_config(&config.config_dir, &app_config)?;

    Ok(format_configured(&electricity))
}

async fn list(
    client: &HttpClient,
    jar: &mut CookieJar,
    args: ElectricityListArgs,
) -> Result<String, AppError> {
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
            return Ok("未查询到可用区域。".to_owned());
        }
        let mut out = String::from("可用区域：\n");
        for area in areas {
            out.push_str(&format!("  {} - {}\n", area.id, area.name));
        }
        out.push_str("\n使用 --area ID 查看楼栋。");
        return Ok(out);
    };

    let Some(building_id) = args.building else {
        let buildings = sdhq::get_buildings(client, jar, &area_id).await?;
        if buildings.is_empty() {
            return Ok(format!("区域 {area_id} 下没有可用楼栋。"));
        }
        let mut out = format!("区域 {area_id} 的楼栋：\n");
        for building in buildings {
            out.push_str(&format!(
                "  {} - {}（{} 层）\n",
                building.id, building.name, building.stories
            ));
        }
        out.push_str("\n使用 --building ID 查看楼层。");
        return Ok(out);
    };

    let Some(floor) = args.floor else {
        let buildings = sdhq::get_buildings(client, jar, &area_id).await?;
        let stories = building_stories(&buildings, &building_id).ok_or_else(|| {
            AppError::usage(format!("未找到楼栋：{building_id}")).with_hint(format!(
                "运行 hust balance electricity list --area {area_id} 查看可用楼栋"
            ))
        })?;
        let mut out = format!("楼栋 {building_id} 的楼层：\n");
        for floor in 1..=stories {
            out.push_str(&format!("  {floor}F\n"));
        }
        out.push_str("\n使用 --floor N 查看房间。");
        return Ok(out);
    };

    let rooms = sdhq::get_rooms(client, jar, &building_id, floor).await?;
    if rooms.is_empty() {
        return Ok(format!("楼栋 {building_id} {floor}F 没有可用房间。"));
    }
    let mut out = format!("楼栋 {building_id} {floor}F 的房间：\n");
    for room in rooms {
        out.push_str(&format!("  {} - {}\n", room.id, room.name));
    }
    out.push_str(&format!(
        "\n使用以下命令保存配置：\n  hust balance electricity config --area {} --building {} --floor {} --room ROOM_ID",
        area_id, building_id, floor
    ));
    Ok(out)
}

fn building_stories(buildings: &[Building], building_id: &str) -> Option<u32> {
    buildings
        .iter()
        .find(|building| building.id == building_id)
        .map(|building| building.stories)
}

fn format_configured(config: &ElectricityConfig) -> String {
    format!(
        "已保存电费配置：\n  区域：{}（{}）\n  楼栋：{}（{}）\n  楼层：{}F\n  房间：{}（{}）\n  地址：{}\n  电表：{}\n",
        config.area_name,
        config.area_id,
        config.building_name,
        config.building_id,
        config.floor,
        config.room_name,
        config.room_id,
        config.room_addr,
        config.meter_id
    )
}

pub fn format_electricity(data: &ElectricityData, config: &ElectricityConfig) -> String {
    let mut out = format!("电费房间：{}\n", config.room_addr);
    out.push_str(&format!("剩余电量：{} {}\n", data.remain_power, data.unit));
    out.push_str(&format!("电表状态：{}\n", data.state));
    out.push_str(&format!(
        "抄表时间：{} {}\n",
        data.read_time.date(),
        data.read_time.time()
    ));
    if let Some(base_price) = data.base_price {
        out.push_str(&format!("基础电价：{base_price} 元/度\n"));
    }
    out
}
