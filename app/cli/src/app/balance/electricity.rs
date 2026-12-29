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
use crate::output::Output;
use crate::providers::sdhq::{self, Area, Building, Room, RoomMeterInfo};

use super::data::{
    AreasData, BuildingsData, ElectricityConfigData, ElectricityQueryData, ElectricityReadingData,
    FloorsData, RoomsData,
};
use crate::state::cookies::CookieJar;
use crate::state::http::HttpClient;

pub async fn run<P: Prompt>(
    client: &HttpClient,
    jar: &mut CookieJar,
    args: ElectricityArgs,
    prompt: &mut P,
) -> Result<Output, AppError> {
    match args.command {
        None => query(client, jar).await,
        Some(ElectricityCommand::Config(args)) => configure(client, jar, args, prompt).await,
        Some(ElectricityCommand::List(args)) => list(client, jar, args).await,
    }
}

async fn query(client: &HttpClient, jar: &mut CookieJar) -> Result<Output, AppError> {
    let electricity_config = load_electricity_config()?;
    let mut site = sdhq::site(client, jar);
    let reading = sdhq::get_electricity_balance(&mut site, &electricity_config.meter_id).await?;
    let data = ElectricityQueryData {
        room: ElectricityConfigData::from(&electricity_config),
        reading: ElectricityReadingData::from(&reading),
    };
    Output::new(&data, &data)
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
) -> Result<Output, AppError> {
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
) -> Result<Output, AppError> {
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
) -> Result<Output, AppError> {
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

    let data = ElectricityConfigData::from(&electricity);
    Output::new(&data, &data)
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
) -> Result<Output, AppError> {
    let Some(area_id) = args.area else {
        let areas = {
            let mut site = sdhq::site(client, jar);
            sdhq::get_areas(&mut site).await?
        };
        let data = AreasData::from(areas.as_slice());
        return Output::new(&data, &data);
    };

    let Some(building_id) = args.building else {
        let buildings = {
            let mut site = sdhq::site(client, jar);
            sdhq::get_buildings(&mut site, &area_id).await?
        };
        let data = BuildingsData::new(&area_id, &buildings);
        return Output::new(&data, &data);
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
        let data = FloorsData {
            area_id,
            building_id,
            floors: (1..=stories).collect(),
        };
        return Output::new(&data, &data);
    };

    let rooms = {
        let mut site = sdhq::site(client, jar);
        sdhq::get_rooms(&mut site, &building_id, floor).await?
    };
    let data = RoomsData::new(&area_id, &building_id, floor, &rooms);
    Output::new(&data, &data)
}

fn building_stories(buildings: &[Building], building_id: &str) -> Option<u32> {
    buildings
        .iter()
        .find(|building| building.id == building_id)
        .map(|building| building.stories)
}
