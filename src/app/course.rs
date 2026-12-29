//! course 命令处理

use std::path::Path;

use rust_decimal::Decimal;

use crate::app::format;
use crate::app::session::Session;
use crate::cli::course::{CourseArgs, CourseCommand};
use crate::error::AppError;
use crate::output::{Hint, HintLevel, Table, Type};
use crate::providers::mhub;
use crate::providers::mhub::school_course::{self, CourseSchedule, SchoolCourse};
use crate::providers::smartcourse;
use crate::providers::smartcourse::course::{self, CourseList};

pub async fn run(args: CourseArgs, dump_dir: Option<&Path>) -> Result<Type, AppError> {
    let CourseArgs { semester, command } = args;
    let mut session = Session::open(dump_dir)?;

    let output = match command {
        Some(CourseCommand::Search(search)) => {
            let mut site = mhub::site(&session.http, &mut session.cookies);
            let courses = school_course::query_courses(&mut site, &search.keyword).await?;
            school_courses_table(&courses, &search.keyword)
        }
        None => {
            let mut site = smartcourse::site(&session.http, &mut session.cookies);
            let list = course::fetch_study_courses(&mut site, semester.as_ref()).await?;
            courses_table(&list)
        }
    };

    session.finish()?;
    Ok(output)
}

fn format_decimal(value: Option<Decimal>) -> String {
    value.map_or_else(|| "-".to_owned(), |value| value.to_string())
}

fn format_hours(value: Option<u32>) -> String {
    value.map_or_else(|| "-".to_owned(), |value| value.to_string())
}

fn courses_table(list: &CourseList) -> Type {
    let CourseList { semester, courses } = list;
    if courses.is_empty() {
        return Hint::new(
            HintLevel::Info,
            format!("{} 未查询到我学的课。", semester.name),
        )
        .into();
    }

    let mut table = Table::new(
        format!("我学的课 · {} · 共 {} 门", semester.name, courses.len()),
        ["课程", "学分", "课时"],
    )
    .index(1);
    for course in courses {
        table.push_row([
            course.name.clone(),
            format_decimal(course.credits),
            format_hours(course.hours),
        ]);
    }
    table.into()
}

fn format_span(start: Option<u32>, end: Option<u32>, unit: &str) -> Option<String> {
    match (start, end) {
        (Some(start), Some(end)) if start == end => Some(format!("第{start}{unit}")),
        (Some(start), Some(end)) => Some(format!("第{start}-{end}{unit}")),
        (Some(start), None) => Some(format!("第{start}{unit}")),
        (None, Some(end)) => Some(format!("至第{end}{unit}")),
        (None, None) => None,
    }
}

fn format_schedule(schedule: &CourseSchedule) -> String {
    let mut parts = Vec::new();
    if let Some(weekday) = schedule
        .weekday
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
    {
        parts.push(weekday.to_owned());
    }
    if let Some(periods) = format_span(schedule.start_period, schedule.end_period, "节") {
        parts.push(periods);
    }
    if let Some(weeks) = format_span(schedule.start_week, schedule.end_week, "周") {
        parts.push(weeks);
    }
    if let Some(classroom) = schedule
        .classroom
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
    {
        parts.push(classroom.to_owned());
    }
    if parts.is_empty() {
        "-".to_owned()
    } else {
        parts.join(" ")
    }
}

fn format_schedules(schedules: &[CourseSchedule]) -> String {
    let rendered: Vec<String> = schedules
        .iter()
        .map(format_schedule)
        .filter(|text| text != "-")
        .collect();
    if rendered.is_empty() {
        "-".to_owned()
    } else {
        rendered.join("；")
    }
}

fn format_teachers(schedules: &[CourseSchedule]) -> String {
    let mut teachers: Vec<&str> = Vec::new();
    for schedule in schedules {
        if let Some(teacher) = schedule
            .teacher
            .as_deref()
            .map(str::trim)
            .filter(|text| !text.is_empty())
            && !teachers.contains(&teacher)
        {
            teachers.push(teacher);
        }
    }
    if teachers.is_empty() {
        "-".to_owned()
    } else {
        teachers.join("、")
    }
}

fn school_courses_table(courses: &[SchoolCourse], keyword: &str) -> Type {
    if courses.is_empty() {
        return Hint::new(
            HintLevel::Info,
            format!("未查询到与 `{keyword}` 相关的课程。"),
        )
        .into();
    }

    let mut table = Table::new(
        format!("全校课程 · {keyword} · 共 {} 条", courses.len()),
        ["课程", "课号", "课堂", "教师", "安排"],
    )
    .index(1);
    for course in courses {
        table.push_row([
            course.name.clone(),
            format::non_empty_or_dash(Some(course.code.as_str())),
            format::non_empty_or_dash(Some(course.class_name.as_str())),
            format_teachers(&course.schedules),
            format_schedules(&course.schedules),
        ]);
    }
    table.into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::output::{Render, Theme};
    use crate::providers::smartcourse::course::{Course, CourseSemester};

    fn sample_semester() -> CourseSemester {
        CourseSemester {
            section_id: "14".to_owned(),
            code: "20011".parse().expect("构造学期代码"),
            name: "2001-2002第一学期".to_owned(),
        }
    }

    fn sample_course(name: &str, credits: Option<Decimal>, hours: Option<u32>) -> Course {
        Course {
            name: name.to_owned(),
            credits,
            hours,
        }
    }

    fn sample_school_course() -> SchoolCourse {
        SchoolCourse {
            name: "C++程序设计（本）".to_owned(),
            code: "DEMO001".to_owned(),
            class_name: "示例课堂1：张三".to_owned(),
            schedules: vec![
                CourseSchedule {
                    teacher: Some("张三".to_owned()),
                    weekday: Some("星期三".to_owned()),
                    classroom: Some("示例楼A101".to_owned()),
                    start_week: Some(3),
                    end_week: Some(12),
                    start_period: Some(7),
                    end_period: Some(8),
                },
                CourseSchedule {
                    teacher: Some("张三".to_owned()),
                    weekday: Some("星期一".to_owned()),
                    classroom: Some("示例楼B201".to_owned()),
                    start_week: Some(3),
                    end_week: Some(12),
                    start_period: Some(9),
                    end_period: Some(12),
                },
            ],
        }
    }

    #[test]
    fn formats_courses_table() {
        let list = CourseList {
            semester: sample_semester(),
            courses: vec![
                sample_course("示例课程甲", Some(Decimal::from(3)), Some(48)),
                sample_course("示例课程乙", Some(Decimal::new(25, 1)), Some(40)),
            ],
        };
        let text = courses_table(&list).human(&Theme::NoColor, 100);
        assert!(
            text.contains("我学的课 · 2001-2002第一学期 · 共 2 门"),
            "{text}"
        );
        assert!(text.contains("示例课程甲"), "{text}");
        assert!(text.contains("3"), "{text}");
        assert!(text.contains("48"), "{text}");
        assert!(text.contains("2.5"), "{text}");
    }

    #[test]
    fn formats_empty_courses_as_hint() {
        let list = CourseList {
            semester: sample_semester(),
            courses: Vec::new(),
        };
        let text = courses_table(&list).human(&Theme::NoColor, 100);
        assert!(
            text.contains("2001-2002第一学期 未查询到我学的课。"),
            "{text}"
        );
    }

    #[test]
    fn formats_school_courses_table() {
        let text =
            school_courses_table(&[sample_school_course()], "C++").human(&Theme::NoColor, 300);
        assert!(text.contains("全校课程 · C++ · 共 1 条"), "{text}");
        assert!(text.contains("C++程序设计（本）"), "{text}");
        assert!(text.contains("DEMO001"), "{text}");
        assert!(text.contains("示例课堂1：张三"), "{text}");
        assert!(text.contains("张三"), "{text}");
        assert!(
            text.contains("星期三 第7-8节 第3-12周 示例楼A101"),
            "{text}"
        );
        assert!(
            text.contains("星期一 第9-12节 第3-12周 示例楼B201"),
            "{text}"
        );
    }

    #[test]
    fn formats_empty_school_courses_as_hint() {
        let text = school_courses_table(&[], "不存在").human(&Theme::NoColor, 100);
        assert!(text.contains("未查询到与 `不存在` 相关的课程。"), "{text}");
    }

    #[test]
    fn formats_schedule_edges() {
        let schedule = CourseSchedule {
            teacher: None,
            weekday: None,
            classroom: None,
            start_week: Some(4),
            end_week: Some(4),
            start_period: Some(2),
            end_period: None,
        };
        assert_eq!(format_schedule(&schedule), "第2节 第4周");

        let empty = CourseSchedule {
            teacher: None,
            weekday: None,
            classroom: None,
            start_week: None,
            end_week: Some(5),
            start_period: None,
            end_period: None,
        };
        assert_eq!(format_schedule(&empty), "至第5周");
        assert_eq!(format_schedules(&[]), "-");
    }
}
