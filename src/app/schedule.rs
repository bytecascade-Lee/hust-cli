//! schedule 命令处理

use std::path::Path;

use jiff::civil::Date;

use crate::app::open_store;
use crate::auth::{session, store};
use crate::cli::schedule::{ScheduleArgs, ScheduleCommand};
use crate::common::time;
use crate::error::AppError;
use crate::output::{Hint, HintLevel, Table, Type};
use crate::providers::hubs;
use crate::providers::hubs::schedule::{self, Course, SemesterWeek, Weekday};
use crate::state::http::HttpClient;

pub async fn run(args: ScheduleArgs, dump_dir: Option<&Path>) -> Result<Type, AppError> {
    let credential_store = open_store();

    let Some(saved) = session::load(&credential_store).map_err(store::to_app_error)? else {
        return Err(AppError::auth_required("未登录").with_hint("运行 hust auth login"));
    };
    let original_cookies = saved.cookies.clone();
    let mut jar = saved.cookies;
    let client = HttpClient::with_dump_dir(dump_dir)?;

    let ScheduleArgs {
        semester,
        date,
        command,
    } = args;

    let output = {
        let mut site = hubs::site(&client, &mut jar);
        match command {
            None => {
                let date = date.unwrap_or_else(time::today);
                let courses = schedule::fetch_schedule_by_date(&mut site, date).await?;
                daily_table(&courses, date)
            }
            Some(ScheduleCommand::Today(today)) => {
                let date = today.date.or(date).unwrap_or_else(time::today);
                let courses = schedule::fetch_schedule_by_date(&mut site, date).await?;
                daily_table(&courses, date)
            }
            Some(ScheduleCommand::Week(week_args)) => {
                let mut semester_code = semester;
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
                weekly_table(&courses, week)
            }
            Some(ScheduleCommand::Semester) => {
                let semester_code = match semester {
                    Some(code) => code,
                    None => schedule::fetch_current_semester(&mut site).await?.code,
                };
                let weeks = schedule::fetch_schedule_by_semester(&mut site, &semester_code).await?;
                semester_table(&weeks)
            }
        }
    };

    if jar != original_cookies {
        session::update_cookies(&credential_store, &jar).map_err(store::to_app_error)?;
    }

    Ok(output)
}

fn non_empty(value: &Option<String>) -> Option<&str> {
    value.as_deref().filter(|text| !text.is_empty())
}

fn classroom_or_default(value: &Option<String>) -> &str {
    non_empty(value).unwrap_or("-")
}

fn daily_table(courses: &[Course], date: Date) -> Type {
    if courses.is_empty() {
        return Hint::new(HintLevel::Info, format!("{date} 无课程安排。")).into();
    }

    let mut table = Table::new(
        format!("课表 · {date}"),
        ["节次", "课程", "教室", "教师", "周次", "方式"],
    )
    .index(1);
    for course in courses {
        table.push_row([
            course.section.clone(),
            course.course_name.clone(),
            classroom_or_default(&course.classroom).to_owned(),
            non_empty(&course.teacher).unwrap_or("-").to_owned(),
            non_empty(&course.week_range).unwrap_or("-").to_owned(),
            non_empty(&course.teaching_mode).unwrap_or("-").to_owned(),
        ]);
    }
    table.into()
}

fn weekly_table(courses: &[Course], week: u32) -> Type {
    if courses.is_empty() {
        return Hint::new(HintLevel::Info, format!("第 {week} 周无课程安排。")).into();
    }

    let mut table = Table::new(
        format!("第 {week} 周课表"),
        ["星期", "节次", "课程", "教室", "教师"],
    )
    .index(1);
    for weekday in Weekday::ALL {
        for course in courses.iter().filter(|course| course.weekday == weekday) {
            table.push_row([
                weekday.chinese().to_owned(),
                course.section.clone(),
                course.course_name.clone(),
                classroom_or_default(&course.classroom).to_owned(),
                non_empty(&course.teacher).unwrap_or("-").to_owned(),
            ]);
        }
    }
    table.into()
}

fn semester_table(weeks: &[SemesterWeek]) -> Type {
    if weeks.is_empty() {
        return Hint::new(HintLevel::Info, "学期课表为空。").into();
    }

    let mut table =
        Table::new("学期课表", ["周次", "日期", "星期", "节次", "课程", "教室"]).index(1);
    for week in weeks {
        let date_range = format!("{} ~ {}", week.start_date, week.end_date);
        for (weekday, day_courses) in week.days() {
            for course in day_courses {
                table.push_row([
                    format!("第 {} 周", week.week),
                    date_range.clone(),
                    weekday.chinese().to_owned(),
                    course.section.clone(),
                    course.course_name.clone(),
                    non_empty(&course.classroom).unwrap_or("-").to_owned(),
                ]);
            }
        }
    }
    table.into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::output::{Render, Theme};
    use crate::providers::hubs::schedule::DaySchedule;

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
    fn formats_daily_schedule() {
        let date = Date::new(2001, 12, 21).expect("构造日期");
        let text = daily_table(&[sample_course(Weekday::Monday)], date).human(&Theme::NoColor, 100);
        assert!(text.contains("课表 · 2001-12-21"), "{text}");
        assert!(text.contains("1-2"), "{text}");
        assert!(text.contains("高等数学"), "{text}");
        assert!(text.contains("张三"), "{text}");
    }

    #[test]
    fn formats_empty_daily_schedule() {
        let date = Date::new(2001, 12, 21).expect("构造日期");
        let text = daily_table(&[], date).human(&Theme::NoColor, 100);
        assert!(text.contains("2001-12-21 无课程安排。"), "{text}");
    }

    #[test]
    fn formats_weekly_schedule_grouped_by_day() {
        let text =
            weekly_table(&[sample_course(Weekday::Wednesday)], 16).human(&Theme::NoColor, 100);
        assert!(text.contains("第 16 周课表"), "{text}");
        assert!(text.contains("周三"), "{text}");
        assert!(text.contains("高等数学"), "{text}");
        assert!(text.contains("示例楼101"), "{text}");
    }

    #[test]
    fn formats_semester_schedule() {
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
        let text = semester_table(&[week]).human(&Theme::NoColor, 120);
        assert!(text.contains("学期课表"), "{text}");
        assert!(text.contains("第 1 周"), "{text}");
        assert!(text.contains("2001-09-01 ~ 2001-09-07"), "{text}");
        assert!(text.contains("周一"), "{text}");
        assert!(text.contains("高等数学"), "{text}");
    }
}
