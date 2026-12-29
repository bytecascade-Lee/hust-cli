//! 电费房间绑定的交互流程

use std::path::Path;

use super::{
    Binding, RoomSource, area_not_found, building_not_found, room_not_found, save_binding,
    validate_floor,
};
use crate::cli::balance::electricity::ElectricityConfigArgs;
use crate::error::AppError;
use crate::interact::{Choice, Prompt};
use crate::output::Output;

pub(super) async fn configure<S: RoomSource, P: Prompt>(
    source: &mut S,
    args: &ElectricityConfigArgs,
    config_dir: &Path,
    prompt: &mut P,
) -> Result<Output, AppError> {
    if !prompt.available() {
        return Err(AppError::interactive("电费配置参数不完整，且当前环境不支持交互选择")
            .with_hint(
                "请提供完整参数：hust balance electricity config --area ID --building ID --floor N --room ID",
            ));
    }

    let area = match args.area.as_deref() {
        Some(area_id) => {
            let areas = source.areas().await?;
            areas
                .into_iter()
                .find(|area| area.id == area_id)
                .ok_or_else(|| area_not_found(area_id))?
        }
        None => {
            let areas = source.areas().await?;
            choose(
                areas,
                prompt,
                "选择区域",
                |area| format!("{}（{}）", area.name, area.id),
                "未查询到可用区域",
            )?
        }
    };

    let building = match args.building.as_deref() {
        Some(building_id) => {
            let buildings = source.buildings(&area.id).await?;
            buildings
                .into_iter()
                .find(|building| building.id == building_id)
                .ok_or_else(|| building_not_found(&area.id, building_id))?
        }
        None => {
            let buildings = source.buildings(&area.id).await?;
            choose(
                buildings,
                prompt,
                "选择楼栋",
                |building| format!("{}（{}）", building.name, building.id),
                "该区域下没有可用楼栋",
            )?
        }
    };

    let floor = match args.floor {
        Some(floor) => {
            validate_floor(floor, building.stories)?;
            floor
        }
        None => {
            if building.stories == 0 {
                return Err(AppError::upstream("该楼栋没有可用楼层"));
            }
            let floors: Vec<u32> = (1..=building.stories).collect();
            choose(
                floors,
                prompt,
                "选择楼层",
                |floor| format!("{floor}F"),
                "该楼栋没有可用楼层",
            )?
        }
    };

    let room = match args.room.as_deref() {
        Some(room_id) => {
            let rooms = source.rooms(&building.id, floor).await?;
            rooms
                .into_iter()
                .find(|room| room.id == room_id)
                .ok_or_else(|| room_not_found(&area.id, &building.id, floor, room_id))?
        }
        None => {
            let rooms = source.rooms(&building.id, floor).await?;
            choose(
                rooms,
                prompt,
                "选择房间",
                |room| format!("{}（{}）", room.name, room.id),
                "该楼层没有可用房间",
            )?
        }
    };

    let binding = Binding {
        area,
        building,
        floor,
        room,
    };
    save_binding(source, binding, config_dir).await
}

fn choose<T: Clone, P: Prompt>(
    items: Vec<T>,
    prompt: &mut P,
    message: &str,
    label: impl Fn(&T) -> String,
    empty_message: &str,
) -> Result<T, AppError> {
    if items.is_empty() {
        return Err(AppError::upstream(empty_message));
    }
    let choices: Vec<Choice> = items.iter().map(|item| Choice::new(label(item))).collect();
    let index = prompt.select(message, &choices, None)?;
    items
        .get(index)
        .cloned()
        .ok_or_else(|| AppError::other("交互选择返回了无效的选项下标"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    use crate::config;
    use crate::config::app_paths::test_subdir;
    use crate::error::ErrorKind;
    use crate::providers::sdhq::{Area, Building, Room, RoomMeterInfo};

    struct FakeSource {
        areas: Vec<Area>,
        buildings: Vec<Building>,
        rooms: Vec<Room>,
        meter: RoomMeterInfo,
        calls: Vec<&'static str>,
    }

    impl FakeSource {
        fn new() -> Self {
            Self {
                areas: vec![Area {
                    id: "AREA-1".to_owned(),
                    name: "测试公寓".to_owned(),
                }],
                buildings: vec![Building {
                    id: "BUILDING-1".to_owned(),
                    name: "测试楼栋".to_owned(),
                    stories: 6,
                }],
                rooms: vec![Room {
                    id: "ROOM-1".to_owned(),
                    name: "501".to_owned(),
                }],
                meter: RoomMeterInfo {
                    room_id: "ROOM-1".to_owned(),
                    room_name: "501".to_owned(),
                    room_addr: "测试公寓·测试楼栋·5层·501".to_owned(),
                    meter_id: "METER-1".to_owned(),
                },
                calls: Vec::new(),
            }
        }
    }

    impl RoomSource for FakeSource {
        async fn areas(&mut self) -> Result<Vec<Area>, AppError> {
            self.calls.push("areas");
            Ok(self.areas.clone())
        }

        async fn buildings(&mut self, _area_id: &str) -> Result<Vec<Building>, AppError> {
            self.calls.push("buildings");
            Ok(self.buildings.clone())
        }

        async fn rooms(&mut self, _building_id: &str, _floor: u32) -> Result<Vec<Room>, AppError> {
            self.calls.push("rooms");
            Ok(self.rooms.clone())
        }

        async fn meter_info(&mut self, _room_id: &str) -> Result<RoomMeterInfo, AppError> {
            self.calls.push("meter");
            Ok(self.meter.clone())
        }
    }

    struct ScriptedPrompt {
        available: bool,
        picks: VecDeque<usize>,
        prompts: Vec<String>,
    }

    impl ScriptedPrompt {
        fn new(available: bool, picks: &[usize]) -> Self {
            Self {
                available,
                picks: picks.iter().copied().collect(),
                prompts: Vec::new(),
            }
        }
    }

    impl Prompt for ScriptedPrompt {
        fn available(&self) -> bool {
            self.available
        }

        fn select(
            &mut self,
            prompt: &str,
            choices: &[Choice],
            _default: Option<usize>,
        ) -> Result<usize, AppError> {
            assert!(!choices.is_empty(), "不应提供空选项");
            self.prompts.push(prompt.to_owned());
            self.picks
                .pop_front()
                .ok_or_else(|| AppError::other("测试脚本缺少选择项"))
        }

        fn confirm(&mut self, _prompt: &str, default: bool) -> Result<bool, AppError> {
            Ok(default)
        }
    }

    fn empty_args() -> ElectricityConfigArgs {
        ElectricityConfigArgs {
            area: None,
            building: None,
            floor: None,
            room: None,
        }
    }

    #[tokio::test]
    async fn interactive_selects_all_missing_fields_and_saves_config() {
        let mut source = FakeSource::new();
        let mut prompt = ScriptedPrompt::new(true, &[0, 0, 4, 0]);
        let config_dir = test_subdir("interactive_electricity/all");

        let result = configure(&mut source, &empty_args(), &config_dir, &mut prompt)
            .await
            .expect("交互配置成功");
        let _ = result;
        assert_eq!(
            prompt.prompts,
            vec!["选择区域", "选择楼栋", "选择楼层", "选择房间"]
        );
        assert_eq!(source.calls, vec!["areas", "buildings", "rooms", "meter"]);

        let saved = config::load_config(&config_dir).expect("读取配置");
        let electricity = saved.balance.electricity.expect("已保存电费配置");
        assert_eq!(electricity.area_id, "AREA-1");
        assert_eq!(electricity.building_id, "BUILDING-1");
        assert_eq!(electricity.floor, 5);
        assert_eq!(electricity.room_id, "ROOM-1");
        assert_eq!(electricity.meter_id, "METER-1");
    }

    #[tokio::test]
    async fn interactive_only_prompts_missing_fields() {
        let mut source = FakeSource::new();
        let mut prompt = ScriptedPrompt::new(true, &[4, 0]);
        let config_dir = test_subdir("interactive_electricity/partial");
        let args = ElectricityConfigArgs {
            area: Some("AREA-1".to_owned()),
            building: Some("BUILDING-1".to_owned()),
            floor: None,
            room: None,
        };

        configure(&mut source, &args, &config_dir, &mut prompt)
            .await
            .expect("交互配置成功");
        assert_eq!(prompt.prompts, vec!["选择楼层", "选择房间"]);
        assert_eq!(source.calls, vec!["areas", "buildings", "rooms", "meter"]);
    }

    #[tokio::test]
    async fn unavailable_prompt_returns_interactive_required_without_network() {
        let mut source = FakeSource::new();
        let mut prompt = ScriptedPrompt::new(false, &[]);
        let config_dir = test_subdir("interactive_electricity/unavailable");

        let error = configure(&mut source, &empty_args(), &config_dir, &mut prompt)
            .await
            .expect_err("应返回交互不可用");
        assert_eq!(error.kind(), ErrorKind::InteractiveRequired);
        assert!(source.calls.is_empty());
    }

    #[tokio::test]
    async fn explicit_args_do_not_prompt() {
        let mut source = FakeSource::new();
        let prompt = ScriptedPrompt::new(true, &[]);
        let config_dir = test_subdir("interactive_electricity/explicit");
        let args = ElectricityConfigArgs {
            area: Some("AREA-1".to_owned()),
            building: Some("BUILDING-1".to_owned()),
            floor: Some(5),
            room: Some("ROOM-1".to_owned()),
        };

        super::super::configure_explicit(&mut source, &args, &config_dir)
            .await
            .expect("显式配置成功");
        assert!(prompt.prompts.is_empty());
    }
}
