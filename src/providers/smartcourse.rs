//! smartcourse.hust.edu.cn 作业列表（服务端渲染 HTML 页面）

pub mod course;

use scraper::{ElementRef, Html, Selector};
use serde::Serialize;

use crate::auth::smartcourse::{CAS_SERVICE_LOGIN_URL, SMARTCOURSE_BASE_URL};
use crate::error::AppError;
use crate::providers::site::{AuthFailurePolicy, HtmlAuth, SiteAuth, SiteClient, SiteSpec};
use crate::state::cookies::CookieJar;
use crate::state::http::HttpClient;

const WORK_LIST_PATH: &str = "/mooc-smartcourse/mooc-ans/mooc2/work/all-task";
const HTML_ACCEPT: &str = "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8";

/// smartcourse 登录页标记
const LOGIN_PAGE_MARKERS: &[&str] = &[
    "passport-smartcourse/login",
    "统一身份认证系统",
    "loginType=4",
];

/// 创建 smartcourse 站点客户端
pub fn site<'a>(client: &'a HttpClient, jar: &'a mut CookieJar) -> SiteClient<'a> {
    site_with(client, jar, SMARTCOURSE_BASE_URL, CAS_SERVICE_LOGIN_URL)
}

/// 创建指定地址的 smartcourse 站点客户端，供测试与自定义入口使用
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
            "smartcourse",
            base_url,
            cas_login_url,
            SiteAuth::Smartcourse,
            AuthFailurePolicy {
                html: HtmlAuth::Contains(LOGIN_PAGE_MARKERS),
                empty: false,
            },
        ),
    )
}

/// 单条作业
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Homework {
    /// 作业标题
    pub title: String,

    /// 所属课程
    pub course: String,

    /// 页面显示的学生状态（如未提交、已完成、待批阅）
    pub status: String,

    /// 页面显示的时间提示（如剩余8236小时44分钟），没有则为空
    pub time: Option<String>,

    /// 作业详情页地址
    pub url: String,
}

/// 一页作业列表
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HomeworkPage {
    pub page: u32,
    pub total_pages: u32,
    pub items: Vec<Homework>,
}

/// 查询指定页作业
pub async fn fetch_page(site: &mut SiteClient<'_>, page: u32) -> Result<HomeworkPage, AppError> {
    if page == 0 {
        return Err(AppError::usage("页码必须大于 0"));
    }
    let html = fetch_page_once(site, page).await?;
    parse_page(&html, page)
}

/// 查询全部页作业
pub async fn fetch_all_pages(site: &mut SiteClient<'_>) -> Result<Vec<HomeworkPage>, AppError> {
    let first = fetch_page(site, 1).await?;
    let total_pages = first.total_pages;
    let mut pages = Vec::with_capacity(total_pages as usize);
    pages.push(first);
    for page in 2..=total_pages {
        pages.push(fetch_page(site, page).await?);
    }
    Ok(pages)
}

async fn fetch_page_once(site: &mut SiteClient<'_>, page: u32) -> Result<String, AppError> {
    let page_text = page.to_string();
    site.get_text(
        WORK_LIST_PATH,
        &[("pageNum", page_text.as_str())],
        &[("Accept", HTML_ACCEPT)],
    )
    .await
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

fn find_script_number(script: &str, key: &str) -> Option<u32> {
    let mut rest = script;
    while let Some(pos) = rest.find(key) {
        let after = &rest[pos + key.len()..];
        let trimmed = after.trim_start();
        if let Some(value) = trimmed.strip_prefix(':') {
            let digits: String = value
                .trim_start()
                .chars()
                .take_while(char::is_ascii_digit)
                .collect();
            if let Ok(number) = digits.parse() {
                return Some(number);
            }
        }
        rest = after;
    }
    None
}

/// 解析 smartcourse 作业列表 HTML
pub fn parse_page(html: &str, requested_page: u32) -> Result<HomeworkPage, AppError> {
    let document = Html::parse_document(html);
    let item_selector = Selector::parse("div.bottomList li")
        .map_err(|e| AppError::upstream(format!("作业页面 HTML 解析失败：{e}")))?;
    let title_selector = Selector::parse("p.overHidden2")
        .map_err(|e| AppError::upstream(format!("作业页面 HTML 解析失败：{e}")))?;
    let status_selector = Selector::parse("span.stuStatus")
        .map_err(|e| AppError::upstream(format!("作业页面 HTML 解析失败：{e}")))?;
    let course_selector = Selector::parse("span.courseName")
        .map_err(|e| AppError::upstream(format!("作业页面 HTML 解析失败：{e}")))?;
    let time_selector = Selector::parse("div.time")
        .map_err(|e| AppError::upstream(format!("作业页面 HTML 解析失败：{e}")))?;
    let script_selector = Selector::parse("script")
        .map_err(|e| AppError::upstream(format!("作业页面 HTML 解析失败：{e}")))?;

    let mut items = Vec::new();
    for item in document.select(&item_selector) {
        let Some(url) = item.value().attr("data") else {
            continue;
        };
        let title = item
            .select(&title_selector)
            .next()
            .map(normalized_text)
            .unwrap_or_default();
        let course = item
            .select(&course_selector)
            .next()
            .map(normalized_text)
            .unwrap_or_default();
        if title.is_empty() && course.is_empty() {
            continue;
        }
        let status = item
            .select(&status_selector)
            .next()
            .map(normalized_text)
            .unwrap_or_default();
        let time = item
            .select(&time_selector)
            .next()
            .map(normalized_text)
            .filter(|value| !value.is_empty());
        items.push(Homework {
            title,
            course,
            status,
            time,
            url: url.to_owned(),
        });
    }

    let scripts: Vec<String> = document
        .select(&script_selector)
        .map(|script| script.text().collect::<String>())
        .collect();
    let page = scripts
        .iter()
        .find_map(|script| find_script_number(script, "nowPage"))
        .unwrap_or(requested_page.max(1));
    let total_pages = scripts
        .iter()
        .find_map(|script| find_script_number(script, "pageNum"))
        .unwrap_or(page)
        .max(1);

    Ok(HomeworkPage {
        page,
        total_pages,
        items,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const PAGE_HTML: &str = r##"<!DOCTYPE html>
<html><head><title>作业列表</title></head><body>
<div class="bottomList"><ul>
<li onclick="goTask(this);" data="https://smartcourse.hust.edu.cn/mooc-ans/mooc2/work/task?workId=1">
  <div class="right-content">
    <p class="overHidden2 fl">第一章作业</p>
    <div class="clearfix"></div>
    <span class="stuStatus statusbg">未提交</span>
    <span class="courseName">《示例课程》</span>
  </div>
  <div class="time notOver"><img src="endTime.png" />剩余10小时30分钟</div>
</li>
<li onclick="goTask(this);" data="https://smartcourse.hust.edu.cn/mooc-ans/mooc2/work/task?workId=2">
  <div class="right-content">
    <p class="overHidden2 fl">第二章作业</p>
    <div class="clearfix"></div>
    <span class="stuStatus">已完成</span>
    <span class="courseName">《示例课程》</span>
  </div>
</li>
</ul></div>
<script>
$("#page").paging({
  nowPage : 2,
  pageNum : 3,
  callback : function(num) { location.href = "/mooc-ans/mooc2/work/all-task?pageNum=" + num; }
});
</script>
</body></html>"##;

    #[test]
    fn parses_items_and_pagination() {
        let page = parse_page(PAGE_HTML, 1).expect("解析页面");
        assert_eq!(page.page, 2);
        assert_eq!(page.total_pages, 3);
        assert_eq!(page.items.len(), 2);

        assert_eq!(page.items[0].title, "第一章作业");
        assert_eq!(page.items[0].course, "《示例课程》");
        assert_eq!(page.items[0].status, "未提交");
        assert_eq!(page.items[0].time.as_deref(), Some("剩余10小时30分钟"));
        assert!(page.items[0].url.contains("workId=1"));

        assert_eq!(page.items[1].title, "第二章作业");
        assert_eq!(page.items[1].status, "已完成");
        assert_eq!(page.items[1].time, None);
    }

    #[test]
    fn uses_requested_page_when_pagination_missing() {
        let html = r#"<html><body><div class="bottomList"><ul></ul></div></body></html>"#;
        let page = parse_page(html, 4).expect("解析页面");
        assert_eq!(page.page, 4);
        assert_eq!(page.total_pages, 4);
        assert!(page.items.is_empty());
    }
}
