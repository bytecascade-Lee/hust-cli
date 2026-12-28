//! course 命令处理

use std::path::Path;

use rust_decimal::Decimal;

use crate::app::session::Session;
use crate::cli::course::CourseArgs;
use crate::error::AppError;
use crate::output::{Hint, HintLevel, Table, Type};
use crate::providers::smartcourse;
use crate::providers::smartcourse::course::{self, CourseList};

pub async fn run(args: CourseArgs, dump_dir: Option<&Path>) -> Result<Type, AppError> {
    let mut session = Session::open(dump_dir)?;

    let list = {
        let mut site = smartcourse::site(&session.http, &mut session.cookies);
        course::fetch_study_courses(&mut site, args.semester.as_ref()).await?
    };

    session.finish()?;
    Ok(courses_table(&list))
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
}
