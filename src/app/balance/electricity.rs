//! balance electricity 命令处理

pub mod interactive;

use std::path::Path;

use crate::app::balance::not_configured_error;
use crate::cli::balance::electricity::{
    ElectricityArgs, ElectricityCommand, ElectricityConfigArgs, ElectricityListArgs,
};
use crate::config::electricity::ElectricityConfig;
use crate::config::{self, app_paths};
use crate::error::AppError;
use crate::interact::Prompt;
use crate::output::{Card, Hint, HintLevel, Table, Type};
use crate::providers::sdhq::{self, Area, Building, ElectricityData, Room, RoomMeterInfo};
use crate::state::cookies::CookieJar;
use crate::state::http::HttpClient;

pub async fn run<P: Prompt>(
    client: &HttpClient,
    jar: &mut CookieJar,
    args: ElectricityArgs,
    prompt: &mut P,
) -> Result<Type, AppError> {
    match args.command {
        None => query(client, jar).await,
        Some(ElectricityCommand::Config(args)) => configure(client, jar, args, prompt).await,
        Some(ElectricityCommand::List(args)) => list(client, jar, args).await,
    }
}

async fn query(client: &HttpClient, jar: &mut CookieJar) -> Result<Type, AppError> {
    let electricity_config = load_electricity_config()?;
    let mut site = sdhq::site(client, jar);
    let data = sdhq::get_electricity_balance(&mut site, &electricity_config.meter_id).await?;
    let mut card = Card::new("电费信息");
    for (label, value) in electricity_entries(&data, &electricity_config) {
        card.push_entry(label, value);
    }
    Ok(card.into())
}

/// 读取电费配置；未配置时返回 `None`
pub(super) fn load_optional_electricity_config() -> Result<Option<ElectricityConfig>, AppError> {
    Ok(config::load_config(app_paths::config_dir())?
        .balance
        .electricity)
}

fn load_electricity_config() -> Result<ElectricityConfig, AppError> {
    load_optional_electricity_config()?.ok_or_else(not_configured_error)
}

/// 电费配置流程使用的数据来源
///
/// 交互流程只依赖此接口，测试可替换为内存数据源，不访问网络。
pub(super) trait RoomSource {
    async fn areas(&mut self) -> Result<Vec<Area>, AppError>;
    async fn buildings(&mut self, area_id: &str) -> Result<Vec<Building>, AppError>;
    async fn rooms(&mut self, building_id: &str, floor: u32) -> Result<Vec<Room>, AppError>;
    async fn meter_info(&mut self, room_id: &str) -> Result<RoomMeterInfo, AppError>;
}

struct LiveSource<'a> {
    client: &'a HttpClient,
    jar: &'a mut CookieJar,
}

impl RoomSource for LiveSource<'_> {
    async fn areas(&mut self) -> Result<Vec<Area>, AppError> {
        let mut site = sdhq::site(self.client, self.jar);
        sdhq::get_areas(&mut site).await
    }

    async fn buildings(&mut self, area_id: &str) -> Result<Vec<Building>, AppError> {
        let mut site = sdhq::site(self.client, self.jar);
        sdhq::get_buildings(&mut site, area_id).await
    }

    async fn rooms(&mut self, building_id: &str, floor: u32) -> Result<Vec<Room>, AppError> {
        let mut site = sdhq::site(self.client, self.jar);
        sdhq::get_rooms(&mut site, building_id, floor).await
    }

    async fn meter_info(&mut self, room_id: &str) -> Result<RoomMeterInfo, AppError> {
        let mut site = sdhq::site(self.client, self.jar);
        sdhq::get_room_meter_info(&mut site, room_id).await
    }
}

/// 已确定的电费房间绑定
pub(super) struct Binding {
    pub(super) area: Area,
    pub(super) building: Building,
    pub(super) floor: u32,
    pub(super) room: Room,
}

async fn configure<P: Prompt>(
    client: &HttpClient,
    jar: &mut CookieJar,
    args: ElectricityConfigArgs,
    prompt: &mut P,
) -> Result<Type, AppError> {
    let mut source = LiveSource { client, jar };
    let config_dir = app_paths::config_dir();
    if args.area.is_some() && args.building.is_some() && args.floor.is_some() && args.room.is_some()
    {
        configure_explicit(&mut source, &args, config_dir).await
    } else {
        interactive::configure(&mut source, &args, config_dir, prompt).await
    }
}

pub(super) async fn configure_explicit<S: RoomSource>(
    source: &mut S,
    args: &ElectricityConfigArgs,
    config_dir: &Path,
) -> Result<Type, AppError> {
    let (Some(area_id), Some(building_id), Some(floor), Some(room_id)) =
        (&args.area, &args.building, args.floor, &args.room)
    else {
        return Err(AppError::usage("电费配置参数不完整"));
    };

    let areas = source.areas().await?;
    let area = areas
        .into_iter()
        .find(|area| &area.id == area_id)
        .ok_or_else(|| area_not_found(area_id))?;

    let buildings = source.buildings(&area.id).await?;
    let building = buildings
        .into_iter()
        .find(|building| &building.id == building_id)
        .ok_or_else(|| building_not_found(&area.id, building_id))?;
    validate_floor(floor, building.stories)?;

    let rooms = source.rooms(&building.id, floor).await?;
    let room = rooms
        .into_iter()
        .find(|room| &room.id == room_id)
        .ok_or_else(|| room_not_found(&area.id, &building.id, floor, room_id))?;

    let binding = Binding {
        area,
        building,
        floor,
        room,
    };
    save_binding(source, binding, config_dir).await
}

pub(super) fn validate_floor(floor: u32, stories: u32) -> Result<(), AppError> {
    if floor == 0 || floor > stories {
        return Err(
            AppError::usage(format!("楼层 {floor} 超出楼栋范围 1..={stories}"))
                .with_hint("运行 hust balance electricity list --area ID --building ID 查看楼层"),
        );
    }
    Ok(())
}

pub(super) async fn save_binding<S: RoomSource>(
    source: &mut S,
    binding: Binding,
    config_dir: &Path,
) -> Result<Type, AppError> {
    let meter_info = source.meter_info(&binding.room.id).await?;
    if meter_info.meter_id.is_empty() {
        return Err(AppError::upstream("该房间未查询到电表信息"));
    }

    let Binding {
        area,
        building,
        floor,
        room,
    } = binding;
    let electricity = ElectricityConfig {
        area_id: area.id,
        area_name: area.name,
        building_id: building.id,
        building_name: building.name,
        floor,
        room_id: room.id,
        room_name: room.name,
        room_addr: meter_info.room_addr,
        meter_id: meter_info.meter_id,
    };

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

pub(super) fn area_not_found(area_id: &str) -> AppError {
    AppError::usage(format!("未找到区域：{area_id}"))
        .with_hint("运行 hust balance electricity list 查看可用区域")
}

pub(super) fn building_not_found(area_id: &str, building_id: &str) -> AppError {
    AppError::usage(format!("未找到楼栋：{building_id}")).with_hint(format!(
        "运行 hust balance electricity list --area {area_id} 查看可用楼栋"
    ))
}

pub(super) fn room_not_found(
    area_id: &str,
    building_id: &str,
    floor: u32,
    room_id: &str,
) -> AppError {
    AppError::usage(format!("未找到房间：{room_id}")).with_hint(format!(
        "运行 hust balance electricity list --area {area_id} --building {building_id} --floor {floor} 查看可用房间"
    ))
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
        let areas = {
            let mut site = sdhq::site(client, jar);
            sdhq::get_areas(&mut site).await?
        };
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
        let buildings = {
            let mut site = sdhq::site(client, jar);
            sdhq::get_buildings(&mut site, &area_id).await?
        };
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
        let buildings = {
            let mut site = sdhq::site(client, jar);
            sdhq::get_buildings(&mut site, &area_id).await?
        };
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

    let rooms = {
        let mut site = sdhq::site(client, jar);
        sdhq::get_rooms(&mut site, &building_id, floor).await?
    };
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
