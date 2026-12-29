//! seat 命令处理

use std::path::Path;

use crate::cli::seat::{SeatArgs, SeatCommand};
use crate::error::AppError;
use crate::output::{Hint, HintLevel, Table, Type};
use crate::providers::inqseat::{self, Building, BuildingState, Classroom, ClassroomStatus};
use crate::state::cookies::CookieJar;
use crate::state::http::HttpClient;

const DEFAULT_CAMPUS: &str = "主校区";

pub async fn run(args: SeatArgs, dump_dir: Option<&Path>) -> Result<Type, AppError> {
    let client = HttpClient::with_dump_dir(dump_dir)?;
    let mut jar = CookieJar::new();
    let mut site = inqseat::site(&client, &mut jar);

    if matches!(args.command, Some(SeatCommand::Campuses)) {
        let campuses = inqseat::fetch_campuses(&mut site).await?;
        return Ok(campuses_table(&campuses));
    }

    if let Some(building) = args
        .building
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
    {
        let state = inqseat::fetch_building_state(&mut site, building).await?;
        return Ok(building_state_table(building, &state));
    }

    let campuses = inqseat::fetch_campuses(&mut site).await?;
    if campuses.is_empty() {
        return Ok(campuses_table(&campuses));
    }
    let campus = resolve_campus(args.campus.as_deref(), &campuses)?;
    let buildings = inqseat::fetch_buildings(&mut site, &campus).await?;
    Ok(buildings_table(&campus, &buildings))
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

fn campuses_table(campuses: &[String]) -> Type {
    if campuses.is_empty() {
        return Hint::new(HintLevel::Info, "未查询到可用校区。").into();
    }

    let mut table = Table::new(format!("可查询校区 · 共 {} 个", campuses.len()), ["校区"]).index(1);
    for campus in campuses {
        table.push_row([campus.clone()]);
    }
    table.into()
}

fn buildings_table(campus: &str, buildings: &[Building]) -> Type {
    if buildings.is_empty() {
        return Hint::new(HintLevel::Info, format!("{campus} 未查询到教学楼。")).into();
    }

    let mut table = Table::new(
        format!("自习座位 · {campus} · 共 {} 栋", buildings.len()),
        ["教学楼", "当前人数", "座位数", "空余座位"],
    )
    .index(1);
    for building in buildings {
        table.push_row([
            building.name.clone(),
            format_count(building.exist),
            building.contain.to_string(),
            format_free(building.free_seats()),
        ]);
    }
    table.into()
}

fn building_state_table(building: &str, state: &BuildingState) -> Type {
    let BuildingState {
        now_lesson,
        classrooms,
    } = state;
    if classrooms.is_empty() {
        return Hint::new(
            HintLevel::Info,
            format!("未查询到教学楼 {building} 的教室信息。"),
        )
        .into();
    }

    let mut title = format!("自习座位 · {building}");
    if let Some(lesson) = current_lesson_label(*now_lesson) {
        title.push_str(&format!(" · {lesson}"));
    }
    title.push_str(&format!(" · 共 {} 间", classrooms.len()));

    let mut table = Table::new(
        title,
        ["教室", "楼层", "当前人数", "座位数", "空余座位", "状态"],
    )
    .index(1);
    for classroom in classrooms {
        table.push_row([
            classroom.class_name.clone(),
            floor_label(&classroom.floor),
            format_count(classroom.exist),
            classroom.contain.to_string(),
            format_free(classroom.free_seats(*now_lesson)),
            status_label(classroom, *now_lesson).to_owned(),
        ]);
    }
    table.into()
}

fn format_count(exist: i32) -> String {
    if exist < 0 {
        "-".to_owned()
    } else {
        exist.to_string()
    }
}

fn format_free(free: Option<u32>) -> String {
    free.map_or_else(|| "-".to_owned(), |value| value.to_string())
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

fn status_label(classroom: &Classroom, now_lesson: f64) -> &'static str {
    match classroom.current_status(now_lesson) {
        ClassroomStatus::InClass => "有课",
        ClassroomStatus::Free => {
            if classroom.exist < 0 {
                "暂无数据"
            } else {
                "无课"
            }
        }
        ClassroomStatus::Break => {
            if classroom.exist < 0 {
                "暂无数据"
            } else {
                "课间"
            }
        }
        ClassroomStatus::Unknown => "未知",
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::output::{Render, Theme};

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
    fn formats_campuses_table() {
        let campuses = vec!["主校区".to_owned(), "同济校区".to_owned()];
        let text = campuses_table(&campuses).human(&Theme::NoColor, 100);
        assert!(text.contains("可查询校区 · 共 2 个"), "{text}");
        assert!(text.contains("主校区"), "{text}");
        assert!(text.contains("同济校区"), "{text}");
    }

    #[test]
    fn formats_buildings_table() {
        let text = buildings_table("主校区", &[sample_building()]).human(&Theme::NoColor, 100);
        assert!(text.contains("自习座位 · 主校区 · 共 1 栋"), "{text}");
        assert!(text.contains("示例楼"), "{text}");
        assert!(text.contains("10"), "{text}");
        assert!(text.contains("100"), "{text}");
        assert!(text.contains("90"), "{text}");
    }

    #[test]
    fn formats_building_state_table() {
        let state = BuildingState {
            now_lesson: 10.0,
            classrooms: vec![
                sample_classroom("101", 4, "0"),
                sample_classroom("102", 3, "1"),
            ],
        };
        let text = building_state_table("示例楼", &state).human(&Theme::NoColor, 120);
        assert!(
            text.contains("自习座位 · 示例楼 · 当前第 10 节 · 共 2 间"),
            "{text}"
        );
        assert!(text.contains("101"), "{text}");
        assert!(text.contains("2层"), "{text}");
        assert!(text.contains("无课"), "{text}");
        assert!(text.contains("32"), "{text}");
        assert!(text.contains("有课"), "{text}");

        // 有课时不展示可用空余座位
        let class_row = text
            .lines()
            .find(|line| line.contains("102"))
            .expect("教室 102 行");
        assert!(class_row.contains("有课"), "{class_row}");
        assert!(class_row.contains('-'), "{class_row}");
    }

    #[test]
    fn formats_break_and_unknown_data() {
        let state = BuildingState {
            now_lesson: 4.5,
            classrooms: vec![
                sample_classroom("101", 6, "0"),
                sample_classroom("102", -1, "0"),
            ],
        };
        let text = building_state_table("示例楼", &state).human(&Theme::NoColor, 120);
        assert!(text.contains("当前课间"), "{text}");
        assert!(text.contains("课间"), "{text}");
        assert!(text.contains("30"), "{text}");
        assert!(text.contains("暂无数据"), "{text}");
    }

    #[test]
    fn formats_empty_results_as_hints() {
        let text = campuses_table(&[]).human(&Theme::NoColor, 80);
        assert!(text.contains("未查询到可用校区"), "{text}");
        let text = buildings_table("主校区", &[]).human(&Theme::NoColor, 80);
        assert!(text.contains("主校区 未查询到教学楼"), "{text}");
        let text = building_state_table(
            "示例楼",
            &BuildingState {
                now_lesson: 1.0,
                classrooms: Vec::new(),
            },
        )
        .human(&Theme::NoColor, 80);
        assert!(text.contains("未查询到教学楼 示例楼 的教室信息"), "{text}");
    }
}
