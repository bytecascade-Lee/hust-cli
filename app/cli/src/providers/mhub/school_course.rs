//! mhub 全校课程查询接口

use serde::Deserialize;

use crate::common::serde_helpers::deserialize_optional_u32;
use crate::error::AppError;
use crate::providers::site::SiteClient;

const COURSE_LIST_PATH: &str = "/wyckController/queryCourseList";

/// 全校课程的一个开课课堂
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct SchoolCourse {
    /// 课程名称
    #[serde(rename = "KCMC")]
    pub name: String,

    /// 课程编号
    #[serde(rename = "KCBH", default)]
    pub code: String,

    /// 课堂名称
    #[serde(rename = "KTMC", default)]
    pub class_name: String,

    /// 上课时间与地点安排
    #[serde(rename = "tr", default)]
    pub schedules: Vec<CourseSchedule>,
}

/// 一个上课时间地点安排
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct CourseSchedule {
    /// 教师姓名
    #[serde(rename = "XM", default)]
    pub teacher: Option<String>,

    /// 星期（如“星期三”）
    #[serde(rename = "XQ", default)]
    pub weekday: Option<String>,

    /// 教室名称
    #[serde(rename = "JSMC", default)]
    pub classroom: Option<String>,

    /// 起始周次
    #[serde(
        rename = "QSZC",
        default,
        deserialize_with = "deserialize_optional_u32"
    )]
    pub start_week: Option<u32>,

    /// 结束周次
    #[serde(
        rename = "JSZC",
        default,
        deserialize_with = "deserialize_optional_u32"
    )]
    pub end_week: Option<u32>,

    /// 起始节次
    #[serde(
        rename = "QSJC",
        default,
        deserialize_with = "deserialize_optional_u32"
    )]
    pub start_period: Option<u32>,

    /// 结束节次
    #[serde(
        rename = "JSJC",
        default,
        deserialize_with = "deserialize_optional_u32"
    )]
    pub end_period: Option<u32>,
}

/// 按课程名称关键字查询全校开课课堂；`keyword` 为空时返回全部记录
pub async fn query_courses(
    site: &mut SiteClient<'_>,
    keyword: &str,
) -> Result<Vec<SchoolCourse>, AppError> {
    site.get_json(COURSE_LIST_PATH, &[("kcmc", keyword)], &[])
        .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_school_course_payload() {
        let payload = r#"[{
            "KKXSLB": 0,
            "ROWZ": 1,
            "KTBH": "DEMO001-01",
            "KTMC": "示例课堂1：张三",
            "KCBH": "DEMO001",
            "KCMC": "C++程序设计（本）",
            "ktbh": "DEMO001-01",
            "tr": [{
                "JSZC": 12,
                "JSJC": "8",
                "XM": "张三",
                "XQ": "星期三",
                "XQS": "3",
                "SFDK": null,
                "QSZC": 3,
                "JSMC": "示例楼A101",
                "QSJC": "7"
            }]
        }]"#;
        let courses: Vec<SchoolCourse> = serde_json::from_str(payload).expect("反序列化全校课程");
        assert_eq!(courses.len(), 1);
        let course = &courses[0];
        assert_eq!(course.name, "C++程序设计（本）");
        assert_eq!(course.code, "DEMO001");
        assert_eq!(course.class_name, "示例课堂1：张三");
        assert_eq!(course.schedules.len(), 1);
        let schedule = &course.schedules[0];
        assert_eq!(schedule.teacher.as_deref(), Some("张三"));
        assert_eq!(schedule.weekday.as_deref(), Some("星期三"));
        assert_eq!(schedule.classroom.as_deref(), Some("示例楼A101"));
        assert_eq!(schedule.start_week, Some(3));
        assert_eq!(schedule.end_week, Some(12));
        assert_eq!(schedule.start_period, Some(7));
        assert_eq!(schedule.end_period, Some(8));
    }

    #[test]
    fn tolerates_missing_optional_fields() {
        let payload = r#"[{"KCMC": "示例课程"}]"#;
        let courses: Vec<SchoolCourse> = serde_json::from_str(payload).expect("反序列化缺省字段");
        assert_eq!(courses.len(), 1);
        assert_eq!(courses[0].code, "");
        assert_eq!(courses[0].class_name, "");
        assert!(courses[0].schedules.is_empty());
    }
}
