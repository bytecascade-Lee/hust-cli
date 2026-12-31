//! smartcourse.hust.edu.cn 我学的课

use std::str::FromStr;

use rust_decimal::Decimal;
use scraper::{ElementRef, Html};
use serde::{Deserialize, Serialize};

use crate::common::semester::SemesterCode;
use crate::error::AppError;
use crate::providers::html;
use crate::providers::site::SiteClient;

const COURSE_PAGE_PATH: &str = "/fyportal-smartcourse/wfw/courselist/course3";
const STUDY_COURSE_PATH: &str = "/fyportal-smartcourse/fyportal/wfw/courselist/getStudyCourse";
const STUDY_PROGRESS_PATH: &str = "/fyportal-smartcourse/fyportal/wfw/courselist/getstudyprogress";
const HTML_ACCEPT: &str = "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8";
const JSON_ACCEPT: &str = "application/json, text/javascript, */*; q=0.01";

/// 课程平台学期选项
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CourseSemester {
    /// 平台内部学期编号（页面下拉项的 value）
    pub section_id: String,

    /// 学期代码（例如 20011）
    pub code: SemesterCode,

    /// 页面显示的学期名称
    pub name: String,
}

/// 我学的课
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Course {
    /// 课程名称
    pub name: String,

    /// 学分
    pub credits: Option<Decimal>,

    /// 课时
    pub hours: Option<u32>,

    /// 课程 ID（`li` 的 `cid` 属性）
    pub course_id: String,

    /// 教学班 ID（`li` 的 `classid` 属性）
    pub class_id: Option<String>,

    /// 个人标识 cpi（`li` 的 `personId` 属性）
    pub person_id: Option<String>,

    /// 课程访问口令，进度接口的 `ckenc` 参数取自 `li` 的 `kcenc` 属性
    pub kc_enc: Option<String>,
}

/// 课程学习进度
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StudyProgress {
    /// 学习进度百分比（`rwdscore` 四舍五入，0-100）
    pub percent: u32,

    /// 任务点总数（`jobcount`）
    pub job_count: u32,

    /// 已完成任务点数（`finishjobcount`）
    pub finish_job_count: u32,
}

#[derive(Debug, Deserialize)]
struct StudyProgressResponse {
    #[serde(default)]
    status: bool,
    #[serde(default)]
    rwdscore: Option<f64>,
    #[serde(default)]
    jobcount: Option<u32>,
    #[serde(default)]
    finishjobcount: Option<u32>,
}

/// 某一学期的我学的课列表
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CourseList {
    pub semester: CourseSemester,
    pub courses: Vec<Course>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct CoursePageInfo {
    current: CourseSemester,
    semesters: Vec<CourseSemester>,
}

/// 查询我学的课
pub async fn fetch_study_courses(
    site: &mut SiteClient<'_>,
    semester: Option<&SemesterCode>,
) -> Result<CourseList, AppError> {
    let page_html = fetch_course_page_once(site).await?;
    let page = parse_course_page(&page_html)?;
    let semester = select_semester(&page, semester)?;
    let courses = fetch_study_courses_fragment_once(site, &semester).await?;
    Ok(CourseList { semester, courses })
}

async fn fetch_course_page_once(site: &mut SiteClient<'_>) -> Result<String, AppError> {
    site.get_text(COURSE_PAGE_PATH, &[], &[("Accept", HTML_ACCEPT)])
        .await
}

async fn fetch_study_courses_fragment_once(
    site: &mut SiteClient<'_>,
    semester: &CourseSemester,
) -> Result<Vec<Course>, AppError> {
    let query = [
        ("searchKcxzid", ""),
        ("moreplat", "0"),
        ("sectionId", semester.section_id.as_str()),
        ("semesterNum", semester.code.as_str()),
        ("coursesource", "0"),
        ("coursename", ""),
        ("searchkkstatus", "0"),
        ("belongSchoolId", "0"),
        ("labelid", "0"),
    ];
    let referer = site.referer(COURSE_PAGE_PATH);
    let headers = [
        ("Accept", HTML_ACCEPT),
        ("X-Requested-With", "XMLHttpRequest"),
        ("Referer", referer.as_str()),
    ];
    let html = site.get_text(STUDY_COURSE_PATH, &query, &headers).await?;
    parse_courses(&html)
}

/// 查询单门课程的学习进度
pub async fn fetch_study_progress(
    site: &mut SiteClient<'_>,
    course: &Course,
) -> Result<StudyProgress, AppError> {
    let class_id = required_course_attr(course, course.class_id.as_deref(), "班级 ID")?;
    let person_id = required_course_attr(course, course.person_id.as_deref(), "个人标识")?;
    let kc_enc = required_course_attr(course, course.kc_enc.as_deref(), "课程口令")?;
    let query = [
        ("personId", person_id),
        ("classId", class_id),
        ("courseId", course.course_id.as_str()),
        ("ckenc", kc_enc),
    ];
    let referer = site.referer(COURSE_PAGE_PATH);
    let headers = [
        ("Accept", JSON_ACCEPT),
        ("X-Requested-With", "XMLHttpRequest"),
        ("Referer", referer.as_str()),
    ];
    let response: StudyProgressResponse =
        site.get_json(STUDY_PROGRESS_PATH, &query, &headers).await?;
    if !response.status {
        return Err(AppError::upstream(format!(
            "smartcourse 学习进度接口返回失败状态（课程「{}」）",
            course.name
        )));
    }
    let percent = response
        .rwdscore
        .unwrap_or_default()
        .round()
        .clamp(0.0, 100.0) as u32;
    Ok(StudyProgress {
        percent,
        job_count: response.jobcount.unwrap_or_default(),
        finish_job_count: response.finishjobcount.unwrap_or_default(),
    })
}

pub(super) fn required_course_attr<'a>(
    course: &Course,
    value: Option<&'a str>,
    name: &str,
) -> Result<&'a str, AppError> {
    value.ok_or_else(|| {
        AppError::upstream(format!(
            "课程「{}」缺少{name}，无法查询课程平台数据",
            course.name
        ))
    })
}

/// 解析课程列表页面，提取当前学期与可选学期
fn parse_course_page(html: &str) -> Result<CoursePageInfo, AppError> {
    let document = Html::parse_document(html);
    let space_box_selector = html::selector("div.spaceBox", "smartcourse 课程页面")?;
    let option_selector =
        html::selector(r#"ul.selectEn_con[name="xq"] li"#, "smartcourse 课程页面")?;
    let selected_selector = html::selector("#stukc .selectEn_name", "smartcourse 课程页面")?;

    let space_box = document.select(&space_box_selector).next();
    let selected = document.select(&selected_selector).next();

    let current_section_id = space_box
        .and_then(|element| element.value().attr("sectionid"))
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .or_else(|| {
            selected
                .and_then(|element| element.value().attr("value"))
                .map(str::trim)
                .filter(|value| !value.is_empty())
        })
        .ok_or_else(|| AppError::upstream("smartcourse 课程页面缺少当前学期编号"))?;
    let current_code_text = space_box
        .and_then(|element| element.value().attr("semesternum"))
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .or_else(|| {
            selected
                .and_then(|element| element.value().attr("semesternum"))
                .map(str::trim)
                .filter(|value| !value.is_empty())
        })
        .ok_or_else(|| AppError::upstream("smartcourse 课程页面缺少当前学期代码"))?;
    let current_code = parse_semester_code(current_code_text)?;

    let mut semesters = Vec::new();
    for option in document.select(&option_selector) {
        let section_id = option
            .value()
            .attr("value")
            .map(str::trim)
            .filter(|value| !value.is_empty() && *value != "0");
        let code_text = option
            .value()
            .attr("semesternum")
            .map(str::trim)
            .filter(|value| !value.is_empty());
        let (Some(section_id), Some(code_text)) = (section_id, code_text) else {
            continue;
        };
        let code = parse_semester_code(code_text)?;
        let name = html::normalized_text(option);
        semesters.push(CourseSemester {
            section_id: section_id.to_owned(),
            code,
            name: if name.is_empty() {
                code_text.to_owned()
            } else {
                name
            },
        });
    }

    let current = semesters
        .iter()
        .find(|semester| semester.section_id == current_section_id && semester.code == current_code)
        .or_else(|| {
            semesters
                .iter()
                .find(|semester| semester.code == current_code)
        })
        .cloned()
        .unwrap_or_else(|| CourseSemester {
            section_id: current_section_id.to_owned(),
            code: current_code,
            name: current_code_text.to_owned(),
        });

    Ok(CoursePageInfo { current, semesters })
}

fn select_semester(
    page: &CoursePageInfo,
    requested: Option<&SemesterCode>,
) -> Result<CourseSemester, AppError> {
    match requested {
        None => Ok(page.current.clone()),
        Some(code) => page
            .semesters
            .iter()
            .find(|semester| &semester.code == code)
            .cloned()
            .ok_or_else(|| {
                let available = page
                    .semesters
                    .iter()
                    .map(|semester| semester.code.to_string())
                    .collect::<Vec<_>>()
                    .join("、");
                AppError::usage(format!("未找到学期 {code}"))
                    .with_hint(format!("可选学期：{available}"))
            }),
    }
}

fn parse_semester_code(value: &str) -> Result<SemesterCode, AppError> {
    value
        .parse()
        .map_err(|e| AppError::upstream(format!("无效的学期代码 `{value}`：{e}")))
}

/// 解析 `getStudyCourse` 返回的课程片段
pub fn parse_courses(html: &str) -> Result<Vec<Course>, AppError> {
    let document = Html::parse_document(html);
    let item_selector = html::selector("li.w_couritem", "smartcourse 课程页面")?;
    let title_selector = html::selector("h3", "smartcourse 课程页面")?;
    let detail_selector = html::selector("dd.myxueke_dd", "smartcourse 课程页面")?;

    let mut courses = Vec::new();
    for item in document.select(&item_selector) {
        let name = item
            .value()
            .attr("cname")
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
            .or_else(|| {
                item.select(&title_selector)
                    .next()
                    .map(html::normalized_text)
            });
        let Some(name) = name.filter(|value| !value.is_empty()) else {
            continue;
        };

        let mut credits = None;
        let mut hours = None;
        for detail in item.select(&detail_selector) {
            let text = html::normalized_text(detail);
            if let Some(value) = text.strip_prefix("学分") {
                credits = parse_decimal(strip_label(value));
            } else if let Some(value) = text.strip_prefix("课时") {
                hours = parse_hours(strip_label(value));
            }
        }

        courses.push(Course {
            name,
            credits,
            hours,
            course_id: non_empty_attr(item, &["cid"]).unwrap_or_default(),
            class_id: non_empty_attr(item, &["classid"]),
            person_id: non_empty_attr(item, &["personId", "personid"]),
            kc_enc: non_empty_attr(item, &["kcenc"]),
        });
    }
    Ok(courses)
}

fn non_empty_attr(item: ElementRef<'_>, names: &[&str]) -> Option<String> {
    names.iter().find_map(|name| {
        item.value()
            .attr(name)
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
    })
}

fn strip_label(value: &str) -> &str {
    value.trim_start_matches(|c: char| c.is_whitespace() || c == '：' || c == ':')
}

fn parse_decimal(value: &str) -> Option<Decimal> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return None;
    }
    Decimal::from_str(trimmed).ok()
}

fn parse_hours(value: &str) -> Option<u32> {
    let digits = value
        .chars()
        .take_while(|c| c.is_ascii_digit())
        .collect::<String>();
    if digits.is_empty() {
        None
    } else {
        digits.parse().ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorKind;

    const PAGE_HTML: &str = r#"<!DOCTYPE html>
<html><body>
<div class="spaceBox" sectionid="14" semesternum="20011" roleid="3">
  <div id="stukc" class="c_list">
    <div class="selectEn wselectEn fl xqselect">
      <p class="selectEn_name" semesternum="20011" value="14">2001-2002第一学期</p>
      <ul class="selectEn_con" name="xq">
        <li value="0">全部</li>
        <li semesternum="20011" value="14">2001-2002第一学期</li>
        <li semesternum="20002" value="13">2000-2001第二学期</li>
      </ul>
    </div>
  </div>
</div>
</body></html>"#;

    const COURSES_HTML: &str = r##"<ul>
<li class="w_couritem" cname="示例课程甲" cid="100" classid="200" personId="300" kcenc="kc-1" ckenc="ck-1" source="1">
  <div class="myxueke_cont"><dl class="myxueke_dl">
    <dt class="myxueke_dt"><h3 class="myxueke_h3"><a href="#">示例课程甲</a></h3></dt>
    <dd class="myxueke_dd">学分：3</dd>
    <dd class="myxueke_dd">课时： 48课时</dd>
  </dl></div>
</li>
<li class="w_couritem" cname="示例课程乙" cid="101" classid="201" personid="301" kcenc="kc-2" source="1">
  <div class="myxueke_cont"><dl class="myxueke_dl">
    <dt class="myxueke_dt"><h3 class="myxueke_h3"><a href="#">示例课程乙</a></h3></dt>
    <dd class="myxueke_dd">学分：2.5</dd>
    <dd class="myxueke_dd">课时： 40课时</dd>
  </dl></div>
</li>
</ul>"##;

    #[test]
    fn parses_course_page_and_options() {
        let page = parse_course_page(PAGE_HTML).expect("解析课程页面");
        assert_eq!(page.current.section_id, "14");
        assert_eq!(page.current.code.as_str(), "20011");
        assert_eq!(page.current.name, "2001-2002第一学期");
        assert_eq!(page.semesters.len(), 2);
        assert_eq!(page.semesters[1].section_id, "13");
        assert_eq!(page.semesters[1].code.as_str(), "20002");
    }

    #[test]
    fn selects_requested_semester() {
        let page = parse_course_page(PAGE_HTML).expect("解析课程页面");
        let code: SemesterCode = "20002".parse().expect("构造学期代码");
        let semester = select_semester(&page, Some(&code)).expect("选择学期");
        assert_eq!(semester.section_id, "13");
        assert_eq!(semester.name, "2000-2001第二学期");

        let missing: SemesterCode = "20991".parse().expect("构造学期代码");
        let error = select_semester(&page, Some(&missing)).expect_err("不存在的学期");
        assert_eq!(error.kind(), ErrorKind::Usage);
    }

    #[test]
    fn parses_course_fragment() {
        let courses = parse_courses(COURSES_HTML).expect("解析课程列表");
        assert_eq!(courses.len(), 2);
        assert_eq!(courses[0].name, "示例课程甲");
        assert_eq!(courses[0].credits, Some(Decimal::from(3)));
        assert_eq!(courses[0].hours, Some(48));
        assert_eq!(courses[0].course_id, "100");
        assert_eq!(courses[0].class_id.as_deref(), Some("200"));
        assert_eq!(courses[0].person_id.as_deref(), Some("300"));
        assert_eq!(courses[0].kc_enc.as_deref(), Some("kc-1"));
        assert_eq!(courses[1].name, "示例课程乙");
        assert_eq!(courses[1].credits, Some(Decimal::new(25, 1)));
        assert_eq!(courses[1].hours, Some(40));
        assert_eq!(courses[1].course_id, "101");
        assert_eq!(courses[1].class_id.as_deref(), Some("201"));
        assert_eq!(courses[1].person_id.as_deref(), Some("301"));
        assert_eq!(courses[1].kc_enc.as_deref(), Some("kc-2"));
    }

    #[test]
    fn parses_missing_credit_and_hours_as_none() {
        let html =
            r#"<ul><li class="w_couritem" cname="示例课程丙" cid="102"><div></div></li></ul>"#;
        let courses = parse_courses(html).expect("解析课程列表");
        assert_eq!(courses.len(), 1);
        assert_eq!(courses[0].credits, None);
        assert_eq!(courses[0].hours, None);
        assert_eq!(courses[0].course_id, "102");
        assert_eq!(courses[0].class_id, None);
        assert_eq!(courses[0].person_id, None);
        assert_eq!(courses[0].kc_enc, None);
    }
}
