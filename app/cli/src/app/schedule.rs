//! schedule 命令处理

use std::path::Path;

use serde::Serialize;

use crate::app::format;
use crate::app::session::Session;
use crate::cli::schedule::{ScheduleArgs, ScheduleCommand};
use crate::common::time;
use crate::error::AppError;
use crate::output::{Hint, HintLevel, Output, Table, Type};
use crate::providers::hubs;
use crate::providers::hubs::schedule::{self, Course, DaySchedule, SemesterWeek, Weekday};

/// 单日或单周课表中的课程
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ScheduleCourseData {
    pub course_name: String,
    pub section: String,
    pub classroom: Option<String>,
    pub teacher: Option<String>,
    pub week_range: Option<String>,
    pub teaching_mode: Option<String>,
    pub weekday: String,
}

impl From<&Course> for ScheduleCourseData {
    fn from(course: &Course) -> Self {
        Self {
            course_name: course.course_name.clone(),
            section: course.section.clone(),
            classroom: course.classroom.clone(),
            teacher: course.teacher.clone(),
            week_range: course.week_range.clone(),
            teaching_mode: course.teaching_mode.clone(),
            weekday: weekday_key(course.weekday).to_owned(),
        }
    }
}

/// 单日课表
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DailyScheduleData {
    pub date: String,
    pub courses: Vec<ScheduleCourseData>,
}

/// 单周课表
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WeeklyScheduleData {
    pub week: u32,
    pub courses: Vec<ScheduleCourseData>,
}

/// 整学期课表中的单日课程
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SemesterCourseData {
    pub course_name: String,
    pub section: String,
    pub classroom: Option<String>,
}

impl From<&DaySchedule> for SemesterCourseData {
    fn from(course: &DaySchedule) -> Self {
        Self {
            course_name: course.course_name.clone(),
            section: course.section.clone(),
            classroom: course.classroom.clone(),
        }
    }
}

/// 整学期课表中的一天
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SemesterDayData {
    pub weekday: String,
    pub courses: Vec<SemesterCourseData>,
}

/// 整学期课表中的一周
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SemesterWeekData {
    pub week: u32,
    pub start_date: String,
    pub end_date: String,
    pub days: Vec<SemesterDayData>,
}

impl From<&SemesterWeek> for SemesterWeekData {
    fn from(week: &SemesterWeek) -> Self {
        Self {
            week: week.week,
            start_date: week.start_date.to_string(),
            end_date: week.end_date.to_string(),
            days: week
                .days()
                .into_iter()
                .map(|(weekday, courses)| SemesterDayData {
                    weekday: weekday_key(weekday).to_owned(),
                    courses: courses.iter().map(SemesterCourseData::from).collect(),
                })
                .collect(),
        }
    }
}

/// 整学期课表
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SemesterScheduleData {
    pub weeks: Vec<SemesterWeekData>,
}

impl From<&[SemesterWeek]> for SemesterScheduleData {
    fn from(weeks: &[SemesterWeek]) -> Self {
        Self {
            weeks: weeks.iter().map(SemesterWeekData::from).collect(),
        }
    }
}

pub async fn run(args: ScheduleArgs, dump_dir: Option<&Path>) -> Result<Output, AppError> {
    let mut session = Session::open(dump_dir)?;

    let ScheduleArgs { command } = args;

    let output = {
        let mut site = hubs::site(&session.http, &mut session.cookies);
        match command {
            None => {
                let date = time::today();
                let courses = schedule::fetch_schedule_by_date(&mut site, date).await?;
                let data = DailyScheduleData {
                    date: date.to_string(),
                    courses: courses.iter().map(ScheduleCourseData::from).collect(),
                };
                Output::new(&data, &data)?
            }
            Some(ScheduleCommand::Today(today)) => {
                let date = today.date.unwrap_or_else(time::today);
                let courses = schedule::fetch_schedule_by_date(&mut site, date).await?;
                let data = DailyScheduleData {
                    date: date.to_string(),
                    courses: courses.iter().map(ScheduleCourseData::from).collect(),
                };
                Output::new(&data, &data)?
            }
            Some(ScheduleCommand::Week(week_args)) => {
                let mut semester_code = week_args.semester;
                let mut week = week_args.week;
                if semester_code.is_none() || week.is_none() {
                    let info = schedule::fetch_week_info(&mut site, time::today()).await?;
                    if semester_code.is_none() {
                        semester_code = Some(info.current_semester.code);
                    }
                    if week.is_none() {
                        week = Some(info.current_week);
                    }
                }
                let semester_code =
                    semester_code.ok_or_else(|| AppError::other("无法确定当前学期"))?;
                let week = week.ok_or_else(|| AppError::other("无法确定当前周"))?;
                let courses =
                    schedule::fetch_schedule_by_week(&mut site, &semester_code, week).await?;
                let data = WeeklyScheduleData {
                    week,
                    courses: courses.iter().map(ScheduleCourseData::from).collect(),
                };
                Output::new(&data, &data)?
            }
            Some(ScheduleCommand::Semester(semester_args)) => {
                let semester_code = match semester_args.semester {
                    Some(code) => code,
                    None => schedule::fetch_current_semester(&mut site).await?.code,
                };
                let weeks = schedule::fetch_schedule_by_semester(&mut site, &semester_code).await?;
                let data = SemesterScheduleData::from(weeks.as_slice());
                Output::new(&data, &data)?
            }
        }
    };

    session.finish()?;
    Ok(output)
}

fn weekday_key(weekday: Weekday) -> &'static str {
    match weekday {
        Weekday::Monday => "monday",
        Weekday::Tuesday => "tuesday",
        Weekday::Wednesday => "wednesday",
        Weekday::Thursday => "thursday",
        Weekday::Friday => "friday",
        Weekday::Saturday => "saturday",
        Weekday::Sunday => "sunday",
    }
}

fn weekday_label(weekday: &str) -> &'static str {
    match weekday {
        "tuesday" => "周二",
        "wednesday" => "周三",
        "thursday" => "周四",
        "friday" => "周五",
        "saturday" => "周六",
        "sunday" => "周日",
        _ => "周一",
    }
}

impl From<&DailyScheduleData> for Type {
    fn from(data: &DailyScheduleData) -> Self {
        if data.courses.is_empty() {
            return Hint::new(HintLevel::Info, format!("{} 无课程安排。", data.date)).into();
        }

        let mut table = Table::new(
            format!("课表 · {}", data.date),
            ["节次", "课程", "教室", "教师", "周次", "方式"],
        )
        .index(1);
        for course in &data.courses {
            table.push_row([
                course.section.clone(),
                course.course_name.clone(),
                format::non_empty_or_dash(course.classroom.as_deref()),
                format::non_empty_or_dash(course.teacher.as_deref()),
                format::non_empty_or_dash(course.week_range.as_deref()),
                format::non_empty_or_dash(course.teaching_mode.as_deref()),
            ]);
        }
        table.into()
    }
}

impl From<&WeeklyScheduleData> for Type {
    fn from(data: &WeeklyScheduleData) -> Self {
        if data.courses.is_empty() {
            return Hint::new(HintLevel::Info, format!("第 {} 周无课程安排。", data.week)).into();
        }

        let mut table = Table::new(
            format!("第 {} 周课表", data.week),
            ["星期", "节次", "课程", "教室", "教师"],
        )
        .index(1);
        for weekday in Weekday::ALL {
            let key = weekday_key(weekday);
            for course in data.courses.iter().filter(|course| course.weekday == key) {
                table.push_row([
                    weekday.chinese().to_owned(),
                    course.section.clone(),
                    course.course_name.clone(),
                    format::non_empty_or_dash(course.classroom.as_deref()),
                    format::non_empty_or_dash(course.teacher.as_deref()),
                ]);
            }
        }
        table.into()
    }
}

impl From<&SemesterScheduleData> for Type {
    fn from(data: &SemesterScheduleData) -> Self {
        if data.weeks.is_empty() {
            return Hint::new(HintLevel::Info, "学期课表为空。").into();
        }

        let mut table =
            Table::new("学期课表", ["周次", "日期", "星期", "节次", "课程", "教室"]).index(1);
        for week in &data.weeks {
            let date_range = format!("{} ~ {}", week.start_date, week.end_date);
            for day in &week.days {
                for course in &day.courses {
                    table.push_row([
                        format!("第 {} 周", week.week),
                        date_range.clone(),
                        weekday_label(&day.weekday).to_owned(),
                        course.section.clone(),
                        course.course_name.clone(),
                        format::non_empty_or_dash(course.classroom.as_deref()),
                    ]);
                }
            }
        }
        table.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::output::{Render, Theme};
    use crate::providers::hubs::schedule::DaySchedule;
    use jiff::civil::Date;

    fn sample_course(weekday: Weekday) -> Course {
        Course {
            course_name: "高等数学".to_owned(),
            section: "1-2".to_owned(),
            classroom: Some("示例楼101".to_owned()),
            teacher: Some("张三".to_owned()),
            week_range: Some("1-16周".to_owned()),
            teaching_mode: Some("线下".to_owned()),
            weekday,
        }
    }

    #[test]
    fn daily_json_is_semantic_and_human_contains_table() {
        let date = Date::new(2001, 12, 21).expect("构造日期");
        let data = DailyScheduleData {
            date: date.to_string(),
            courses: vec![ScheduleCourseData::from(&sample_course(Weekday::Monday))],
        };
        let output = Output::new(&data, &data).expect("构造输出");

        assert_eq!(output.data()["date"], "2001-12-21");
        assert_eq!(output.data()["courses"][0]["course_name"], "高等数学");
        assert_eq!(output.data()["courses"][0]["weekday"], "monday");
        assert_eq!(output.data()["courses"][0]["teacher"], "张三");

        let text = output.human().human(&Theme::NoColor, 100);
        assert!(text.contains("课表 · 2001-12-21"), "{text}");
        assert!(text.contains("1-2"), "{text}");
        assert!(text.contains("高等数学"), "{text}");
        assert!(text.contains("张三"), "{text}");
    }

    #[test]
    fn empty_daily_keeps_array_and_shows_hint() {
        let data = DailyScheduleData {
            date: "2001-12-21".to_owned(),
            courses: Vec::new(),
        };
        let output = Output::new(&data, &data).expect("构造输出");
        assert_eq!(output.data()["courses"], serde_json::json!([]));
        let text = output.human().human(&Theme::NoColor, 100);
        assert!(text.contains("2001-12-21 无课程安排。"), "{text}");
    }

    #[test]
    fn weekly_json_is_semantic_and_human_groups_by_day() {
        let data = WeeklyScheduleData {
            week: 16,
            courses: vec![ScheduleCourseData::from(&sample_course(Weekday::Wednesday))],
        };
        let output = Output::new(&data, &data).expect("构造输出");

        assert_eq!(output.data()["week"], 16);
        assert_eq!(output.data()["courses"][0]["weekday"], "wednesday");

        let text = output.human().human(&Theme::NoColor, 100);
        assert!(text.contains("第 16 周课表"), "{text}");
        assert!(text.contains("周三"), "{text}");
        assert!(text.contains("高等数学"), "{text}");
        assert!(text.contains("示例楼101"), "{text}");
    }

    #[test]
    fn semester_json_is_semantic_and_human_contains_weeks() {
        let week = SemesterWeek {
            week: 1,
            start_date: Date::new(2001, 9, 1).expect("构造日期"),
            end_date: Date::new(2001, 9, 7).expect("构造日期"),
            monday: vec![DaySchedule {
                course_name: "高等数学".to_owned(),
                section: "1-2".to_owned(),
                classroom: Some("示例楼101".to_owned()),
            }],
            tuesday: vec![],
            wednesday: vec![],
            thursday: vec![],
            friday: vec![],
            saturday: vec![],
            sunday: vec![],
        };
        let data = SemesterScheduleData::from(&[week][..]);
        let output = Output::new(&data, &data).expect("构造输出");

        assert_eq!(output.data()["weeks"][0]["week"], 1);
        assert_eq!(output.data()["weeks"][0]["start_date"], "2001-09-01");
        assert_eq!(output.data()["weeks"][0]["days"][0]["weekday"], "monday");
        assert_eq!(
            output.data()["weeks"][0]["days"][0]["courses"][0]["course_name"],
            "高等数学"
        );

        let text = output.human().human(&Theme::NoColor, 120);
        assert!(text.contains("学期课表"), "{text}");
        assert!(text.contains("第 1 周"), "{text}");
        assert!(text.contains("2001-09-01 ~ 2001-09-07"), "{text}");
        assert!(text.contains("周一"), "{text}");
        assert!(text.contains("高等数学"), "{text}");
    }
}
