//! petyxy.hust.edu.cn 学校体育体测成绩（服务端渲染 HTML 页面）

use std::fmt;
use std::str::FromStr;

use scraper::{ElementRef, Html, Selector};
use serde::{Deserialize, Serialize};

use crate::auth::petyxy::{CAS_SERVICE_LOGIN_URL, PETYXY_BASE_URL};
use crate::error::AppError;
use crate::providers::site::{AuthFailurePolicy, HtmlAuth, SiteAuth, SiteClient, SiteSpec};
use crate::state::cookies::CookieJar;
use crate::state::http::HttpClient;

const RESULT_PATH: &str = "/pft/app/resultList";
const HTML_ACCEPT: &str = "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8";

/// 体育平台登录页标记
const LOGIN_PAGE_MARKERS: &[&str] = &[
    "公共体育立体化信息平台 - 登录",
    "pass.hust.edu.cn/cas/login",
    "/ggtypt/login",
];

/// 体测学期编号
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize)]
#[serde(transparent)]
pub struct SemesterId(String);

impl SemesterId {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for SemesterId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromStr for SemesterId {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            return Err("体测学期编号不能为空".to_owned());
        }
        Ok(Self(trimmed.to_owned()))
    }
}

/// 可选体测学期
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SportSemester {
    pub id: SemesterId,
    pub name: String,
}

/// 单项体测结果
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SportItem {
    /// 项目名称
    pub name: String,

    /// 结果（如 `22.6`、`181.6 cm`、`暂无/暂无`）
    pub value: String,

    /// `/` 后的得分
    pub score: Option<String>,

    /// 等级或状态（如 `正常`、`及格`、`不及格`）
    pub rating: Option<String>,
}

/// 某一学期的体测成绩页面
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SportReport {
    /// 当前页面所选学期编号；由页面下拉选项与当前标题匹配得到
    pub semester_id: Option<SemesterId>,

    /// 当前页面所选学期名称
    pub semester_name: String,

    /// 页面可选择的全部学期
    pub semesters: Vec<SportSemester>,

    /// 体测状态（如 `缺项`）
    pub status: Option<String>,

    /// 总分
    pub total: Option<String>,

    /// 体测项目
    pub items: Vec<SportItem>,
}

/// 创建学校体育站点客户端
pub fn site<'a>(client: &'a HttpClient, jar: &'a mut CookieJar) -> SiteClient<'a> {
    site_with(client, jar, PETYXY_BASE_URL, CAS_SERVICE_LOGIN_URL)
}

/// 创建指定地址的学校体育站点客户端，供测试与自定义入口使用
pub fn site_with<'a>(
    client: &'a HttpClient,
    jar: &'a mut CookieJar,
    base_url: &str,
    cas_login_url: &str,
) -> SiteClient<'a> {
    SiteClient::new(
        client,
        jar,
        SiteSpec::new(
            "学校体育",
            base_url,
            cas_login_url,
            SiteAuth::Petyxy,
            AuthFailurePolicy {
                html: HtmlAuth::Contains(LOGIN_PAGE_MARKERS),
                empty: false,
            },
        ),
    )
}

/// 查询体测成绩；`semester` 为空时使用页面默认展示的当前学期
pub async fn fetch_report(
    site: &mut SiteClient<'_>,
    semester: Option<&SemesterId>,
) -> Result<SportReport, AppError> {
    let query: Vec<(&str, &str)> = match semester {
        Some(semester) => vec![("periodId", semester.as_str())],
        None => vec![("newPage", "1")],
    };
    let html = site
        .get_text(RESULT_PATH, &query, &[("Accept", HTML_ACCEPT)])
        .await?;
    parse_report(&html, semester)
}

fn selector(expr: &str) -> Result<Selector, AppError> {
    Selector::parse(expr).map_err(|e| AppError::upstream(format!("体测页面 HTML 解析失败：{e}")))
}

fn normalized_text(element: ElementRef<'_>) -> String {
    element
        .text()
        .collect::<Vec<_>>()
        .join(" ")
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

fn parse_result_and_score(text: &str) -> (String, Option<String>) {
    let text = text.trim();
    if let Some((value, rest)) = text.split_once(" /") {
        let value = value.trim();
        let score = rest.split('/').next().unwrap_or("").trim();
        if !value.is_empty() {
            return (
                value.to_owned(),
                (!score.is_empty()).then(|| score.to_owned()),
            );
        }
    }
    (text.to_owned(), None)
}

fn parse_semesters(document: &Html) -> Result<Vec<SportSemester>, AppError> {
    let script_selector = selector("script")?;
    for script in document.select(&script_selector) {
        let text: String = script.text().collect();
        let Some(marker) = text.find("picker.setData(") else {
            continue;
        };
        let after_marker = &text[marker + "picker.setData(".len()..];
        let Some(start) = after_marker.find('[') else {
            continue;
        };
        let array_text = &after_marker[start..];
        let Some(end) = array_text.find("])") else {
            continue;
        };
        let json = &array_text[..=end];
        let raw: Vec<RawSemester> = serde_json::from_str(json)
            .map_err(|e| AppError::upstream(format!("体测学期选项解析失败：{e}")))?;
        return Ok(raw
            .into_iter()
            .filter_map(|semester| {
                let value = match semester.value {
                    serde_json::Value::String(value) => value,
                    serde_json::Value::Number(value) => value.to_string(),
                    _ => return None,
                };
                let text = semester.text.trim().to_owned();
                if text.is_empty() || value.trim().is_empty() {
                    return None;
                }
                Some(SportSemester {
                    id: SemesterId(value),
                    name: text,
                })
            })
            .collect());
    }
    Ok(Vec::new())
}

fn parse_items(document: &Html) -> Result<Vec<SportItem>, AppError> {
    let item_selector = selector("ul.sportContent li.cgCellItem")?;
    let label_selector = selector(".cgCellItemLabel")?;
    let right_selector = selector(".cgCellItemRight")?;
    let main_selector = selector(".cgCellItemMain")?;
    let status_selector = selector(".sportTestStatus")?;

    let mut items = Vec::new();
    for element in document.select(&item_selector) {
        let name = element
            .select(&label_selector)
            .next()
            .map(normalized_text)
            .unwrap_or_default();
        if name.is_empty() {
            continue;
        }

        let main = element.select(&main_selector).next();
        let rating = main
            .and_then(|main| main.select(&status_selector).next())
            .map(normalized_text)
            .filter(|text| !text.is_empty());
        let right = element
            .select(&right_selector)
            .next()
            .map(normalized_text)
            .unwrap_or_default();
        let value_source = if right.is_empty() {
            main.map(normalized_text).unwrap_or_default()
        } else {
            right
        };
        let (value, score) = parse_result_and_score(&value_source);
        items.push(SportItem {
            name,
            value,
            score,
            rating,
        });
    }

    Ok(items)
}

/// 解析体测成绩页面 HTML
pub fn parse_report(html: &str, requested: Option<&SemesterId>) -> Result<SportReport, AppError> {
    let document = Html::parse_document(html);
    let picker_selector = selector("#pickerBtn")?;
    let semester_name = document
        .select(&picker_selector)
        .next()
        .map(normalized_text)
        .unwrap_or_default();

    let all_items = parse_items(&document)?;
    if all_items.is_empty() {
        return Err(AppError::upstream("体测成绩页面解析失败：未找到体测项目"));
    }

    let mut status = None;
    let mut total = None;
    let mut items = Vec::with_capacity(all_items.len());
    for item in all_items {
        match item.name.as_str() {
            "体测状态" => {
                if !item.value.is_empty() {
                    status = Some(item.value);
                }
            }
            "总分" => {
                if !item.value.is_empty() {
                    total = Some(item.value);
                }
            }
            _ => items.push(item),
        }
    }

    let semesters = parse_semesters(&document)?;
    let semester_id = semesters
        .iter()
        .find(|semester| semester.name == semester_name)
        .map(|semester| semester.id.clone())
        .or_else(|| requested.cloned());

    Ok(SportReport {
        semester_id,
        semester_name,
        semesters,
        status,
        total,
        items,
    })
}

#[derive(Debug, Deserialize)]
struct RawSemester {
    text: String,
    value: serde_json::Value,
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE_HTML: &str = r##"<html><body>
        <header><div id="pickerBtn">2026-2027学年第一学期</div></header>
        <ul class="sportContent">
            <li class="cgCellItem">
                <div class="cgCellItemLabel">体测状态</div>
                <div class="cgCellItemRight">缺项</div>
            </li>
            <li class="cgCellItem">
                <div class="cgCellItemLabel">BMI</div>
                <div class="cgCellItemMain"><span class="sportTestStatus">正常</span></div>
                <div class="cgCellItemRight">20.8 /100</div>
            </li>
            <li class="cgCellItem">
                <div class="cgCellItemLabel"><div>1000米</div></div>
                <div class="cgCellItemMain"><span class="sportTestStatus">不及格</span></div>
                <div class="cgCellItemRight">4'30 /0/</div>
            </li>
            <li class="cgCellItem">
                <div class="cgCellItemLabel">左/右视力</div>
                <div class="cgCellItemRight">5.0/5.0</div>
            </li>
            <li class="cgCellItem">
                <div class="cgCellItemLabel"></div>
                <div class="cgCellItemMain">暂无</div>
            </li>
            <li class="cgCellItem">
                <div class="cgCellItemLabel">总分</div>
                <div class="cgCellItemRight">78.5</div>
            </li>
        </ul>
        <script>picker.setData([{"text":"2026-2027学年第一学期","value":2026},{"text":"2025-2026学年第二学期","value":20252}]);</script>
    </body></html>"##;

    #[test]
    fn parses_semesters_and_items() {
        let report = parse_report(PAGE_HTML, None).expect("解析体测页面");
        assert_eq!(report.semester_name, "2026-2027学年第一学期");
        assert_eq!(
            report.semester_id.as_ref().map(SemesterId::as_str),
            Some("2026")
        );
        assert_eq!(report.semesters.len(), 2);
        assert_eq!(report.semesters[1].id.as_str(), "20252");
        assert_eq!(report.status.as_deref(), Some("缺项"));
        assert_eq!(report.total.as_deref(), Some("78.5"));
        assert_eq!(report.items.len(), 3);

        let bmi = &report.items[0];
        assert_eq!(bmi.name, "BMI");
        assert_eq!(bmi.value, "20.8");
        assert_eq!(bmi.score.as_deref(), Some("100"));
        assert_eq!(bmi.rating.as_deref(), Some("正常"));

        let run = &report.items[1];
        assert_eq!(run.name, "1000米");
        assert_eq!(run.value, "4'30");
        assert_eq!(run.score.as_deref(), Some("0"));

        let vision = &report.items[2];
        assert_eq!(vision.value, "5.0/5.0");
        assert!(vision.score.is_none());
        assert!(vision.rating.is_none());
    }

    #[test]
    fn falls_back_to_requested_semester() {
        let requested: SemesterId = "20252".parse().expect("解析学期编号");
        let html = PAGE_HTML.replace(
            "<div id=\"pickerBtn\">2026-2027学年第一学期</div>",
            "<div id=\"pickerBtn\">未知学期</div>",
        );
        let report = parse_report(&html, Some(&requested)).expect("解析体测页面");
        assert_eq!(report.semester_name, "未知学期");
        assert_eq!(report.semester_id, Some(requested));
    }

    #[test]
    fn parses_semester_id() {
        let id: SemesterId = " 20252 ".parse().expect("解析体测学期编号");
        assert_eq!(id.as_str(), "20252");
        assert!("   ".parse::<SemesterId>().is_err());
    }

    #[test]
    fn value_without_score_is_preserved() {
        assert_eq!(
            parse_result_and_score("181.6 cm"),
            ("181.6 cm".to_owned(), None)
        );
        assert_eq!(
            parse_result_and_score("9 /50/"),
            ("9".to_owned(), Some("50".to_owned()))
        );
    }
}
