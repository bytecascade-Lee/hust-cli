//! 电费房间配置

use serde::{Deserialize, Serialize};

/// 已配置的电费房间信息
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ElectricityConfig {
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
