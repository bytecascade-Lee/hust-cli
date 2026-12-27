//! smartcourse.hust.edu.cn 作业列表（服务端渲染 HTML 页面）

pub mod course;

use scraper::{ElementRef, Html, Selector};
use serde::Serialize;
use url::Url;

use crate::auth::smartcourse::{CAS_SERVICE_LOGIN_URL, SMARTCOURSE_BASE_URL};
use crate::error::{AppError, ErrorKind};
use crate::state::cookies::CookieJar;
use crate::state::http::{HttpClient, HttpResponse};

const WORK_LIST_PATH: &str = "/mooc-smartcourse/mooc-ans/mooc2/work/all-task";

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
pub async fn fetch_page(
    client: &HttpClient,
    jar: &mut CookieJar,
    page: u32,
) -> Result<HomeworkPage, AppError> {
    fetch_page_at(
        client,
        jar,
        SMARTCOURSE_BASE_URL,
        CAS_SERVICE_LOGIN_URL,
        page,
    )
    .await
}

/// 查询全部页作业
pub async fn fetch_all_pages(
    client: &HttpClient,
    jar: &mut CookieJar,
) -> Result<Vec<HomeworkPage>, AppError> {
    fetch_all_pages_at(client, jar, SMARTCOURSE_BASE_URL, CAS_SERVICE_LOGIN_URL).await
}

pub async fn fetch_page_at(
    client: &HttpClient,
    jar: &mut CookieJar,
    base_url: &str,
    cas_login_url: &str,
    page: u32,
) -> Result<HomeworkPage, AppError> {
    if page == 0 {
        return Err(AppError::usage("页码必须大于 0"));
    }

    if !crate::auth::smartcourse::has_session_cookie(jar, base_url) {
        crate::auth::smartcourse::login_at(client, jar, cas_login_url, base_url).await?;
    }

    match fetch_page_once(client, jar, base_url, page).await {
        Ok(html) => parse_page(&html, page),
        Err(err) if err.kind() == ErrorKind::AuthRequired => {
            crate::auth::smartcourse::login_at(client, jar, cas_login_url, base_url).await?;
            let html = fetch_page_once(client, jar, base_url, page).await?;
            parse_page(&html, page)
        }
        Err(err) => Err(err),
    }
}

pub async fn fetch_all_pages_at(
    client: &HttpClient,
    jar: &mut CookieJar,
    base_url: &str,
    cas_login_url: &str,
) -> Result<Vec<HomeworkPage>, AppError> {
    let first = fetch_page_at(client, jar, base_url, cas_login_url, 1).await?;
    let total_pages = first.total_pages;
    let mut pages = Vec::with_capacity(total_pages as usize);
    pages.push(first);
    for page in 2..=total_pages {
        pages.push(fetch_page_at(client, jar, base_url, cas_login_url, page).await?);
    }
    Ok(pages)
}

async fn fetch_page_once(
    client: &HttpClient,
    jar: &mut CookieJar,
    base_url: &str,
    page: u32,
) -> Result<String, AppError> {
    let base = base_url.trim_end_matches('/');
    let url = Url::parse(&format!("{base}{WORK_LIST_PATH}?pageNum={page}"))
        .map_err(|e| AppError::other(format!("无效的 smartcourse 请求地址：{e}")))?;
    let headers = [(
        "Accept",
        "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
    )];
    let response = client.get(&url, jar, &headers, false).await?;
    if is_auth_failure(&response) {
        return Err(AppError::auth_required("smartcourse 登录已失效"));
    }
    if !response.status.is_success() {
        return Err(AppError::upstream(format!(
            "smartcourse 作业列表返回 HTTP {}",
            response.status.as_u16()
        )));
    }
    String::from_utf8(response.body)
        .map_err(|e| AppError::upstream(format!("smartcourse 作业列表返回非 UTF-8 文本：{e}")))
}

fn is_auth_failure(response: &HttpResponse) -> bool {
    if matches!(response.status.as_u16(), 401 | 403) || response.status.is_redirection() {
        return true;
    }
    let text = String::from_utf8_lossy(&response.body);
    text.contains("passport-smartcourse/login")
        || text.contains("统一身份认证系统")
        || text.contains("loginType=4")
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
