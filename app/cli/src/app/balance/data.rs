//! balance 输出 DTO 与人类可读渲染

use std::fmt;
use std::str::FromStr;

use rust_decimal::Decimal;
use rust_decimal::RoundingStrategy;
use serde::Serialize;

use crate::common::amount::Amount;
use crate::config::electricity::ElectricityConfig;
use crate::output::{Card, Hint, HintLevel, Table, Type};
use crate::providers::hkwxy;
use crate::providers::one;
use crate::providers::sdhq;

/// 电费读数
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(super) struct ElectricityReadingData {
    pub remain_power: String,
    pub unit: String,
    pub state: String,
    pub read_time: String,
    pub base_price: Option<String>,
}

impl From<&sdhq::ElectricityData> for ElectricityReadingData {
    fn from(data: &sdhq::ElectricityData) -> Self {
        Self {
            remain_power: data.remain_power.to_string(),
            unit: data.unit.clone(),
            state: data.state.clone(),
            read_time: data.read_time.to_string(),
            base_price: data.base_price.map(|price| price.to_string()),
        }
    }
}

/// 余额总览
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(super) struct BalanceData {
    pub school_card: Amount,
    pub internet_fees: Amount,
    pub electricity: Option<ElectricityReadingData>,
}

impl BalanceData {
    pub fn new(balance: &one::Balance, electricity: Option<&sdhq::ElectricityData>) -> Self {
        Self {
            school_card: balance.school_card,
            internet_fees: balance.internet_fees,
            electricity: electricity.map(ElectricityReadingData::from),
        }
    }
}

fn electricity_human_value(data: &ElectricityReadingData) -> String {
    match data
        .base_price
        .as_deref()
        .and_then(|price| Decimal::from_str(price).ok())
        .zip(Decimal::from_str(&data.remain_power).ok())
    {
        Some((base_price, remain_power)) => {
            let remaining = (remain_power * base_price)
                .round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero);
            format!("￥{remaining}")
        }
        None => format!("{} {}", data.remain_power, data.unit),
    }
}

impl From<&BalanceData> for Type {
    fn from(data: &BalanceData) -> Self {
        let mut table = Table::new("余额", ["类型", "余额"])
            .row(["校园卡".to_owned(), format!("￥{}", data.school_card)])
            .row(["网费".to_owned(), format!("￥{}", data.internet_fees)]);
        table = match data.electricity.as_ref() {
            Some(electricity) => table.row_with_display(
                [
                    "电费".to_owned(),
                    format!("{} {}", electricity.remain_power, electricity.unit),
                ],
                ["电费".to_owned(), electricity_human_value(electricity)],
            ),
            None => table.row(["电费".to_owned(), "未配置".to_owned()]),
        };
        table.into()
    }
}

/// 校园卡余额
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(super) struct BalanceCardData {
    pub school_card: Amount,
}

impl From<&one::Balance> for BalanceCardData {
    fn from(balance: &one::Balance) -> Self {
        Self {
            school_card: balance.school_card,
        }
    }
}

impl From<&BalanceCardData> for Type {
    fn from(data: &BalanceCardData) -> Self {
        Card::new("余额")
            .subtitle("校园卡")
            .entry("金额", format!("{} 元", data.school_card))
            .into()
    }
}

/// 流量数值与单位
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(super) struct TrafficData {
    pub value: String,
    pub unit: String,
}

impl From<&hkwxy::Traffic> for TrafficData {
    fn from(traffic: &hkwxy::Traffic) -> Self {
        Self {
            value: traffic.value.to_string(),
            unit: traffic.unit.clone(),
        }
    }
}

impl fmt::Display for TrafficData {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", self.value, self.unit)
    }
}

/// 一项流量使用情况
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(super) struct NetUsageData {
    pub name: String,
    pub used: Option<TrafficData>,
    pub remaining: Option<TrafficData>,
    pub total: Option<TrafficData>,
}

impl From<&hkwxy::NetUsage> for NetUsageData {
    fn from(usage: &hkwxy::NetUsage) -> Self {
        Self {
            name: usage.name.clone(),
            used: usage.used.as_ref().map(TrafficData::from),
            remaining: usage.remaining.as_ref().map(TrafficData::from),
            total: usage.total.as_ref().map(TrafficData::from),
        }
    }
}

/// 校园网余额
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(super) struct NetBalanceData {
    pub plan: Option<String>,
    pub balance: Option<Amount>,
    pub expires_on: Option<String>,
    pub usages: Vec<NetUsageData>,
}

impl From<&hkwxy::NetPlan> for NetBalanceData {
    fn from(plan: &hkwxy::NetPlan) -> Self {
        Self {
            plan: plan.plan.clone(),
            balance: plan.balance,
            expires_on: plan.expires_on.map(|date| date.to_string()),
            usages: plan.usages.iter().map(NetUsageData::from).collect(),
        }
    }
}

fn net_usage_value(usage: &NetUsageData) -> String {
    let mut parts = Vec::new();
    if let Some(used) = &usage.used {
        parts.push(format!("已用 {used}"));
    }
    match (&usage.remaining, &usage.total) {
        (Some(remaining), Some(total)) => {
            parts.push(format!("剩余 {remaining} / 共 {total}"));
        }
        (Some(remaining), None) => parts.push(format!("剩余 {remaining}")),
        (None, Some(total)) => parts.push(format!("共 {total}")),
        (None, None) => {}
    }
    parts.join("，")
}

impl From<&NetBalanceData> for Type {
    fn from(data: &NetBalanceData) -> Self {
        let mut card = Card::new("余额").subtitle("网费");
        if let Some(plan_name) = &data.plan {
            card.push_entry("套餐", plan_name.clone());
        }
        if let Some(balance) = data.balance {
            card.push_entry("余额", format!("{balance} 元"));
        }
        if let Some(expires_on) = &data.expires_on {
            card.push_entry("到期时间", expires_on.clone());
        }
        for usage in &data.usages {
            let value = net_usage_value(usage);
            if !value.is_empty() {
                card.push_entry(usage.name.clone(), value);
            }
        }
        card.into()
    }
}

/// 电费房间配置
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(super) struct ElectricityConfigData {
    pub area_id: String,
    pub area_name: String,
    pub building_id: String,
    pub building_name: String,
    pub floor: u32,
    pub room_id: String,
    pub room_name: String,
    pub room_addr: String,
    pub meter_id: String,
}

impl From<&ElectricityConfig> for ElectricityConfigData {
    fn from(config: &ElectricityConfig) -> Self {
        Self {
            area_id: config.area_id.clone(),
            area_name: config.area_name.clone(),
            building_id: config.building_id.clone(),
            building_name: config.building_name.clone(),
            floor: config.floor,
            room_id: config.room_id.clone(),
            room_name: config.room_name.clone(),
            room_addr: config.room_addr.clone(),
            meter_id: config.meter_id.clone(),
        }
    }
}

impl From<&ElectricityConfigData> for Type {
    fn from(config: &ElectricityConfigData) -> Self {
        Card::new("电费配置")
            .subtitle("已保存")
            .entry("区域", format!("{} · {}", config.area_name, config.area_id))
            .entry(
                "楼栋",
                format!("{} · {}", config.building_name, config.building_id),
            )
            .entry("楼层", format!("{}F", config.floor))
            .entry("房间", format!("{} · {}", config.room_name, config.room_id))
            .entry("地址", config.room_addr.clone())
            .entry("电表", config.meter_id.clone())
            .into()
    }
}

/// 电费信息
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(super) struct ElectricityQueryData {
    pub room: ElectricityConfigData,
    #[serde(flatten)]
    pub reading: ElectricityReadingData,
}

impl From<&ElectricityQueryData> for Type {
    fn from(data: &ElectricityQueryData) -> Self {
        let mut card = Card::new("电费信息")
            .entry("电费房间", data.room.room_addr.clone())
            .entry(
                "剩余电量",
                format!("{} {}", data.reading.remain_power, data.reading.unit),
            )
            .entry("电表状态", data.reading.state.clone())
            .entry("抄表时间", data.reading.read_time.replace('T', " "));
        if let Some(base_price) = &data.reading.base_price {
            card.push_entry("基础电价", format!("{base_price} 元/度"));
        }
        card.into()
    }
}

/// 区域
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(super) struct AreaData {
    pub id: String,
    pub name: String,
}

/// 区域列表
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(super) struct AreasData {
    pub areas: Vec<AreaData>,
}

impl From<&[sdhq::Area]> for AreasData {
    fn from(areas: &[sdhq::Area]) -> Self {
        Self {
            areas: areas
                .iter()
                .map(|area| AreaData {
                    id: area.id.clone(),
                    name: area.name.clone(),
                })
                .collect(),
        }
    }
}

impl From<&AreasData> for Type {
    fn from(data: &AreasData) -> Self {
        if data.areas.is_empty() {
            return Hint::new(HintLevel::Info, "未查询到可用区域。").into();
        }
        let mut table = Table::new("可用区域", ["ID", "名称"]).index(1);
        for area in &data.areas {
            table.push_row([area.id.clone(), area.name.clone()]);
        }
        table.into()
    }
}

/// 楼栋
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(super) struct BuildingData {
    pub id: String,
    pub name: String,
    pub stories: u32,
}

/// 楼栋列表
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(super) struct BuildingsData {
    pub area_id: String,
    pub buildings: Vec<BuildingData>,
}

impl BuildingsData {
    pub fn new(area_id: &str, buildings: &[sdhq::Building]) -> Self {
        Self {
            area_id: area_id.to_owned(),
            buildings: buildings
                .iter()
                .map(|building| BuildingData {
                    id: building.id.clone(),
                    name: building.name.clone(),
                    stories: building.stories,
                })
                .collect(),
        }
    }
}

impl From<&BuildingsData> for Type {
    fn from(data: &BuildingsData) -> Self {
        if data.buildings.is_empty() {
            return Hint::new(
                HintLevel::Info,
                format!("区域 {} 下没有可用楼栋。", data.area_id),
            )
            .into();
        }
        let mut table = Table::new(
            format!("楼栋列表 · 区域 {}", data.area_id),
            ["ID", "名称", "楼层数"],
        )
        .index(1);
        for building in &data.buildings {
            table.push_row([
                building.id.clone(),
                building.name.clone(),
                format!("{} 层", building.stories),
            ]);
        }
        table.into()
    }
}

/// 楼层列表
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(super) struct FloorsData {
    pub area_id: String,
    pub building_id: String,
    pub floors: Vec<u32>,
}

impl From<&FloorsData> for Type {
    fn from(data: &FloorsData) -> Self {
        if data.floors.is_empty() {
            return Hint::new(
                HintLevel::Info,
                format!("楼栋 {} 没有可用楼层。", data.building_id),
            )
            .into();
        }
        let mut table =
            Table::new(format!("楼层列表 · 楼栋 {}", data.building_id), ["楼层"]).index(1);
        for floor in &data.floors {
            table.push_row([format!("{floor}F")]);
        }
        table.into()
    }
}

/// 房间
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(super) struct RoomData {
    pub id: String,
    pub name: String,
}

/// 房间列表
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(super) struct RoomsData {
    pub area_id: String,
    pub building_id: String,
    pub floor: u32,
    pub rooms: Vec<RoomData>,
}

impl RoomsData {
    pub fn new(area_id: &str, building_id: &str, floor: u32, rooms: &[sdhq::Room]) -> Self {
        Self {
            area_id: area_id.to_owned(),
            building_id: building_id.to_owned(),
            floor,
            rooms: rooms
                .iter()
                .map(|room| RoomData {
                    id: room.id.clone(),
                    name: room.name.clone(),
                })
                .collect(),
        }
    }
}

impl From<&RoomsData> for Type {
    fn from(data: &RoomsData) -> Self {
        if data.rooms.is_empty() {
            return Hint::new(
                HintLevel::Info,
                format!("楼栋 {} {}F 没有可用房间。", data.building_id, data.floor),
            )
            .into();
        }
        let mut table = Table::new(
            format!("房间列表 · 楼栋 {} {}F", data.building_id, data.floor),
            ["ID", "名称"],
        )
        .index(1);
        for room in &data.rooms {
            table.push_row([room.id.clone(), room.name.clone()]);
        }
        table.into()
    }
}
