//! smartcourse.hust.edu.cn 我学的课

use std::str::FromStr;

use rust_decimal::Decimal;
use scraper::{Html, Selector};
use serde::Serialize;
use url::form_urlencoded;

use crate::auth::smartcourse::{CAS_SERVICE_LOGIN_URL, SMARTCOURSE_BASE_URL};
use crate::common::semester::SemesterCode;
use crate::error::{AppError, ErrorKind};
use crate::state::cookies::CookieJar;
use crate::state::http::HttpClient;

use super::{is_auth_failure, normalized_text};

const COURSE_PAGE_PATH: &str = "/fyportal-smartcourse/wfw/courselist/course3";
const STUDY_COURSE_PATH: &str = "/fyportal-smartcourse/fyportal/wfw/courselist/getStudyCourse";
const HTML_ACCEPT: &str = "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8";

/// 课程平台学期选项
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CourseSemester {
    /// 平台内部学期编号（页面下拉项的 value）
    pub section_id: String,

    /// 学期代码（例如 20261）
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
    client: &HttpClient,
    jar: &mut CookieJar,
    semester: Option<&SemesterCode>,
) -> Result<CourseList, AppError> {
    fetch_study_courses_at(
        client,
        jar,
        SMARTCOURSE_BASE_URL,
        CAS_SERVICE_LOGIN_URL,
        semester,
    )
    .await
}

/// 查询指定平台的我的课列表；`semester` 缺省使用课程页面当前选中的学期
pub async fn fetch_study_courses_at(
    client: &HttpClient,
    jar: &mut CookieJar,
    base_url: &str,
    cas_login_url: &str,
    semester: Option<&SemesterCode>,
) -> Result<CourseList, AppError> {
    if !crate::auth::smartcourse::has_session_cookie(jar, base_url) {
        crate::auth::smartcourse::login_at(client, jar, cas_login_url, base_url).await?;
    }

    match fetch_study_courses_once(client, jar, base_url, semester).await {
        Ok(list) => Ok(list),
        Err(err) if err.kind() == ErrorKind::AuthRequired => {
            crate::auth::smartcourse::login_at(client, jar, cas_login_url, base_url).await?;
            fetch_study_courses_once(client, jar, base_url, semester).await
        }
        Err(err) => Err(err),
    }
}

async fn fetch_study_courses_once(
    client: &HttpClient,
    jar: &mut CookieJar,
    base_url: &str,
    requested_semester: Option<&SemesterCode>,
) -> Result<CourseList, AppError> {
    let page_html = fetch_course_page_once(client, jar, base_url).await?;
    let page = parse_course_page(&page_html)?;
    let semester = select_semester(&page, requested_semester)?;
    let courses = fetch_study_courses_fragment_once(client, jar, base_url, &semester).await?;
    Ok(CourseList { semester, courses })
}

async fn fetch_course_page_once(
    client: &HttpClient,
    jar: &mut CookieJar,
    base_url: &str,
) -> Result<String, AppError> {
    let base = base_url.trim_end_matches('/');
    let url = url::Url::parse(&format!("{base}{COURSE_PAGE_PATH}"))
        .map_err(|e| AppError::other(format!("无效的 smartcourse 课程页面地址：{e}")))?;
    let response = client
        .get(&url, jar, &[("Accept", HTML_ACCEPT)], false)
        .await?;
    if is_auth_failure(&response) {
        return Err(AppError::auth_required("smartcourse 登录已失效"));
    }
    if !response.status.is_success() {
        return Err(AppError::upstream(format!(
            "smartcourse 课程页面返回 HTTP {}",
            response.status.as_u16()
        )));
    }
    String::from_utf8(response.body)
        .map_err(|e| AppError::upstream(format!("smartcourse 课程页面返回非 UTF-8 文本：{e}")))
}

async fn fetch_study_courses_fragment_once(
    client: &HttpClient,
    jar: &mut CookieJar,
    base_url: &str,
    semester: &CourseSemester,
) -> Result<Vec<Course>, AppError> {
    let base = base_url.trim_end_matches('/');
    let query = form_urlencoded::Serializer::new(String::new())
        .append_pair("searchKcxzid", "")
        .append_pair("moreplat", "0")
        .append_pair("sectionId", &semester.section_id)
        .append_pair("semesterNum", semester.code.as_str())
        .append_pair("coursesource", "0")
        .append_pair("coursename", "")
        .append_pair("searchkkstatus", "0")
        .append_pair("belongSchoolId", "0")
        .append_pair("labelid", "0")
        .finish();
    let url = url::Url::parse(&format!("{base}{STUDY_COURSE_PATH}?{query}"))
        .map_err(|e| AppError::other(format!("无效的 smartcourse 课程列表地址：{e}")))?;
    let referer = format!("{base}{COURSE_PAGE_PATH}");
    let headers = [
        ("Accept", HTML_ACCEPT),
        ("X-Requested-With", "XMLHttpRequest"),
        ("Referer", referer.as_str()),
    ];
    let response = client.get(&url, jar, &headers, false).await?;
    if is_auth_failure(&response) {
        return Err(AppError::auth_required("smartcourse 登录已失效"));
    }
    if !response.status.is_success() {
        return Err(AppError::upstream(format!(
            "smartcourse 课程列表返回 HTTP {}",
            response.status.as_u16()
        )));
    }
    let html = String::from_utf8(response.body)
        .map_err(|e| AppError::upstream(format!("smartcourse 课程列表返回非 UTF-8 文本：{e}")))?;
    parse_courses(&html)
}

fn selector(expr: &str) -> Result<Selector, AppError> {
    Selector::parse(expr)
        .map_err(|e| AppError::upstream(format!("smartcourse 课程页面解析失败：{e}")))
}

/// 解析课程列表页面，提取当前学期与可选学期
fn parse_course_page(html: &str) -> Result<CoursePageInfo, AppError> {
    let document = Html::parse_document(html);
    let space_box_selector = selector("div.spaceBox")?;
    let option_selector = selector(r#"ul.selectEn_con[name="xq"] li"#)?;
    let selected_selector = selector("#stukc .selectEn_name")?;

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
        let name = normalized_text(option);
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
    let item_selector = selector("li.w_couritem")?;
    let title_selector = selector("h3")?;
    let detail_selector = selector("dd.myxueke_dd")?;

    let mut courses = Vec::new();
    for item in document.select(&item_selector) {
        let name = item
            .value()
            .attr("cname")
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(str::to_owned)
            .or_else(|| item.select(&title_selector).next().map(normalized_text));
        let Some(name) = name.filter(|value| !value.is_empty()) else {
            continue;
        };

        let mut credits = None;
        let mut hours = None;
        for detail in item.select(&detail_selector) {
            let text = normalized_text(detail);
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
        });
    }
    Ok(courses)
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

    const PAGE_HTML: &str = r#"<!DOCTYPE html>
<html><body>
<div class="spaceBox" sectionid="14" semesternum="20261" roleid="3">
  <div id="stukc" class="c_list">
    <div class="selectEn wselectEn fl xqselect">
      <p class="selectEn_name" semesternum="20261" value="14">2026-2027第一学期</p>
      <ul class="selectEn_con" name="xq">
        <li value="0">全部</li>
        <li semesternum="20261" value="14">2026-2027第一学期</li>
        <li semesternum="20252" value="13">2025-2026第二学期</li>
      </ul>
    </div>
  </div>
</div>
</body></html>"#;

    const COURSES_HTML: &str = r##"<ul>
<li class="w_couritem" cname="示例课程甲" cid="100" source="1">
  <div class="myxueke_cont"><dl class="myxueke_dl">
    <dt class="myxueke_dt"><h3 class="myxueke_h3"><a href="#">示例课程甲</a></h3></dt>
    <dd class="myxueke_dd">学分：3</dd>
    <dd class="myxueke_dd">课时： 48课时</dd>
  </dl></div>
</li>
<li class="w_couritem" cname="示例课程乙" cid="101" source="1">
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
        assert_eq!(page.current.code.as_str(), "20261");
        assert_eq!(page.current.name, "2026-2027第一学期");
        assert_eq!(page.semesters.len(), 2);
        assert_eq!(page.semesters[1].section_id, "13");
        assert_eq!(page.semesters[1].code.as_str(), "20252");
    }

    #[test]
    fn selects_requested_semester() {
        let page = parse_course_page(PAGE_HTML).expect("解析课程页面");
        let code: SemesterCode = "20252".parse().expect("构造学期代码");
        let semester = select_semester(&page, Some(&code)).expect("选择学期");
        assert_eq!(semester.section_id, "13");
        assert_eq!(semester.name, "2025-2026第二学期");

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
        assert_eq!(courses[1].name, "示例课程乙");
        assert_eq!(courses[1].credits, Some(Decimal::new(25, 1)));
        assert_eq!(courses[1].hours, Some(40));
    }

    #[test]
    fn parses_missing_credit_and_hours_as_none() {
        let html = r#"<ul><li class="w_couritem" cname="示例课程丙"><div></div></li></ul>"#;
        let courses = parse_courses(html).expect("解析课程列表");
        assert_eq!(courses.len(), 1);
        assert_eq!(courses[0].credits, None);
        assert_eq!(courses[0].hours, None);
    }
}
