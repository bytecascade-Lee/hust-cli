//! schedule 命令处理

use jiff::civil::Date;

use crate::app::open_store;
use crate::auth::{session, store};
use crate::cli::schedule::{ScheduleArgs, ScheduleCommand};
use crate::common::time;
use crate::config::{Config, CredentialStoreKind};
use crate::error::AppError;
use crate::providers::hubs::schedule::{self, Course, SemesterWeek, Weekday};
use crate::state::http::HttpClient;

pub async fn run(
    store_kind: Option<CredentialStoreKind>,
    args: ScheduleArgs,
) -> Result<String, AppError> {
    let config = Config::resolve(store_kind)?;
    let credential_store = open_store(&config)?;

    let Some(saved) = session::load(credential_store.as_ref()).map_err(store::to_app_error)? else {
        return Err(AppError::auth_required("未登录").with_hint("运行 hust auth login"));
    };
    let original_cookies = saved.cookies.clone();
    let mut jar = saved.cookies;
    let client = HttpClient::new()?;

    let ScheduleArgs {
        semester,
        date,
        command,
    } = args;

    let output = match command {
        None => {
            let date = date.unwrap_or_else(time::today);
            let courses = schedule::fetch_schedule_by_date(&client, &mut jar, date).await?;
            format_daily(&courses, date)
        }
        Some(ScheduleCommand::Today(today)) => {
            let date = today.date.or(date).unwrap_or_else(time::today);
            let courses = schedule::fetch_schedule_by_date(&client, &mut jar, date).await?;
            format_daily(&courses, date)
        }
        Some(ScheduleCommand::Week(week_args)) => {
            let mut semester_code = semester;
            let mut week = week_args.week;
            if semester_code.is_none() || week.is_none() {
                let info = schedule::fetch_week_info(&client, &mut jar, time::today()).await?;
                if semester_code.is_none() {
                    semester_code = Some(info.current_semester.code);
                }
                if week.is_none() {
                    week = Some(info.current_week);
                }
            }
            let semester_code = semester_code.ok_or_else(|| AppError::other("无法确定当前学期"))?;
            let week = week.ok_or_else(|| AppError::other("无法确定当前周"))?;
            let courses =
                schedule::fetch_schedule_by_week(&client, &mut jar, &semester_code, week).await?;
            format_weekly(&courses, week)
        }
        Some(ScheduleCommand::Semester) => {
            let semester_code = match semester {
                Some(code) => code,
                None => {
                    schedule::fetch_current_semester(&client, &mut jar)
                        .await?
                        .code
                }
            };
            let weeks =
                schedule::fetch_schedule_by_semester(&client, &mut jar, &semester_code).await?;
            format_semester(&weeks)
        }
    };

    if jar != original_cookies {
        session::update_cookies(credential_store.as_ref(), &jar).map_err(store::to_app_error)?;
    }

    Ok(output)
}

fn non_empty(value: &Option<String>) -> Option<&str> {
    value.as_deref().filter(|text| !text.is_empty())
}

fn classroom_or_default(value: &Option<String>) -> &str {
    non_empty(value).unwrap_or("未知")
}

fn format_daily(courses: &[Course], date: Date) -> String {
    if courses.is_empty() {
        return format!("{date} 无课程安排。");
    }

    let mut out = format!("日期：{date}\n");
    for course in courses {
        out.push_str(&format!(
            "\n节次：{}（{}）\n",
            course.section,
            course.weekday.chinese()
        ));
        out.push_str(&format!("课程：{}\n", course.course_name));
        out.push_str(&format!(
            "教室：{}\n",
            classroom_or_default(&course.classroom)
        ));
        if let Some(teacher) = non_empty(&course.teacher) {
            out.push_str(&format!("教师：{teacher}\n"));
        }
        if let Some(week_range) = non_empty(&course.week_range) {
            out.push_str(&format!("周次：{week_range}\n"));
        }
        if let Some(mode) = non_empty(&course.teaching_mode) {
            out.push_str(&format!("授课方式：{mode}\n"));
        }
    }
    out
}

fn format_weekly(courses: &[Course], week: u32) -> String {
    if courses.is_empty() {
        return format!("第 {week} 周无课程安排。");
    }

    let mut out = format!("第 {week} 周课表：\n");
    for weekday in Weekday::ALL {
        let day_courses: Vec<&Course> = courses
            .iter()
            .filter(|course| course.weekday == weekday)
            .collect();
        if day_courses.is_empty() {
            continue;
        }
        out.push_str(&format!("\n{}：\n", weekday.chinese()));
        for course in day_courses {
            out.push_str(&format!(
                "  {} | {} | {}\n",
                course.section,
                course.course_name,
                classroom_or_default(&course.classroom)
            ));
            if let Some(teacher) = non_empty(&course.teacher) {
                out.push_str(&format!("      教师：{teacher}\n"));
            }
        }
    }
    out
}

fn format_semester(weeks: &[SemesterWeek]) -> String {
    if weeks.is_empty() {
        return "学期课表为空。".to_owned();
    }

    let mut out = String::from("学期课表：\n");
    for week in weeks {
        out.push_str(&format!(
            "\n第 {} 周（{} ~ {}）\n",
            week.week, week.start_date, week.end_date
        ));
        for (weekday, day_courses) in week.days() {
            if day_courses.is_empty() {
                continue;
            }
            out.push_str(&format!("  {}：\n", weekday.chinese()));
            for course in day_courses {
                out.push_str(&format!(
                    "    {} | {} | {}\n",
                    course.section,
                    course.course_name,
                    classroom_or_default(&course.classroom)
                ));
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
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
        let date = Date::new(2026, 12, 21).expect("构造日期");
        let text = format_daily(&[sample_course(Weekday::Monday)], date);
        assert!(text.contains("日期：2026-12-21"), "{text}");
        assert!(text.contains("节次：1-2（周一）"), "{text}");
        assert!(text.contains("课程：高等数学"), "{text}");
        assert!(text.contains("教师：张三"), "{text}");
    }

    #[test]
    fn formats_empty_daily_schedule() {
        let date = Date::new(2026, 12, 21).expect("构造日期");
        assert_eq!(format_daily(&[], date), "2026-12-21 无课程安排。");
    }

    #[test]
    fn formats_weekly_schedule_grouped_by_day() {
        let text = format_weekly(&[sample_course(Weekday::Wednesday)], 16);
        assert!(text.starts_with("第 16 周课表："), "{text}");
        assert!(text.contains("周三："), "{text}");
        assert!(text.contains("  1-2 | 高等数学 | 示例楼101"), "{text}");
        assert!(text.contains("教师：张三"), "{text}");
    }

    #[test]
    fn formats_semester_schedule() {
        let week = SemesterWeek {
            week: 1,
            start_date: Date::new(2026, 9, 1).expect("构造日期"),
            end_date: Date::new(2026, 9, 7).expect("构造日期"),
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
        let text = format_semester(&[week]);
        assert!(
            text.contains("第 1 周（2026-09-01 ~ 2026-09-07）"),
            "{text}"
        );
        assert!(text.contains("周一："), "{text}");
        assert!(text.contains("1-2 | 高等数学 | 示例楼101"), "{text}");
    }
}
