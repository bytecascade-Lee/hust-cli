//! register.hust.edu.cn 学期注册信息（服务端渲染 HTML 页面）

use jiff::civil::DateTime;
use scraper::{ElementRef, Html, Selector};

use crate::auth::register::{CAS_SERVICE_LOGIN_URL, REGISTER_BASE_URL};
use crate::common::time;
use crate::error::AppError;
use crate::providers::site::{AuthFailurePolicy, HtmlAuth, SiteAuth, SiteClient, SiteSpec};
use crate::state::cookies::CookieJar;
use crate::state::http::HttpClient;

const REGISTER_PATH: &str = "/Query/Zcztxx";
const HTML_ACCEPT: &str = "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8";

/// 学期注册登录页标记
const LOGIN_PAGE_MARKERS: &[&str] = &[
    "学生注册与基本信息管理系统",
    "pass.hust.edu.cn/cas/login",
    "/caslogin",
];

/// 单条学期注册记录
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Registration {
    /// 学期名称（如 `2001年秋季`）
    pub term: String,

    /// 班级（转专业时可能随学期变化）
    pub class_name: Option<String>,

    /// 注册状态（如 `已注册`）
    pub status: String,

    /// 注册时间
    pub registered_at: Option<DateTime>,
}

/// 创建学期注册站点客户端
pub fn site<'a>(client: &'a HttpClient, jar: &'a mut CookieJar) -> SiteClient<'a> {
    site_with(client, jar, REGISTER_BASE_URL, CAS_SERVICE_LOGIN_URL)
}

/// 创建指定地址的学期注册站点客户端，供测试与自定义入口使用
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
            "学期注册",
            base_url,
            cas_login_url,
            SiteAuth::Register,
            AuthFailurePolicy {
                html: HtmlAuth::Contains(LOGIN_PAGE_MARKERS),
                empty: false,
            },
        ),
    )
}

/// 查询学期注册信息
pub async fn fetch_registrations(site: &mut SiteClient<'_>) -> Result<Vec<Registration>, AppError> {
    let html = site
        .get_text(REGISTER_PATH, &[], &[("Accept", HTML_ACCEPT)])
        .await?;
    parse_registrations(&html)
}

fn selector(expr: &str) -> Result<Selector, AppError> {
    Selector::parse(expr)
        .map_err(|e| AppError::upstream(format!("注册信息页面 HTML 解析失败：{e}")))
}

fn is_icon_char(ch: char) -> bool {
    ch.is_control() || matches!(ch, '\u{E000}'..='\u{F8FF}' | '\u{F0000}'..='\u{FFFFD}')
}

fn normalized_text(element: ElementRef<'_>) -> String {
    let cleaned: String = element
        .text()
        .flat_map(str::chars)
        .filter(|ch| !is_icon_char(*ch))
        .collect();
    cleaned.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn header_name(cell: ElementRef<'_>, chinese: &Selector) -> String {
    cell.select(chinese)
        .next()
        .map(normalized_text)
        .filter(|text| !text.is_empty())
        .unwrap_or_else(|| normalized_text(cell))
}

/// 解析学期注册信息页面 HTML
pub fn parse_registrations(html: &str) -> Result<Vec<Registration>, AppError> {
    let document = Html::parse_document(html);
    if document
        .select(&selector("dl.statusItem")?)
        .next()
        .is_some()
    {
        parse_status_timeline(&document)
    } else {
        parse_personal_table(&document)
    }
}

/// 解析 `/Query/Zcztxx` 当前的“我的注册状态”时间线页面
fn parse_status_timeline(document: &Html) -> Result<Vec<Registration>, AppError> {
    let table_selector = selector("dl.statusItem table")?;
    let row_selector = selector("tr")?;
    let cell_selector = selector("td")?;
    let mut registrations = Vec::new();
    for table in document.select(&table_selector) {
        let mut rows = table.select(&row_selector);
        let Some(header_row) = rows.next() else {
            continue;
        };
        let headers: Vec<String> = header_row
            .select(&cell_selector)
            .filter(|cell| cell.value().attr("rowspan").is_none())
            .map(|cell| normalized_text(cell))
            .collect();
        let term_index = parse_header_index(&headers, &["学期"], "学期")?;
        let status_index = parse_header_index(&headers, &["状态", "注册状态"], "注册状态")?;
        let time_index = parse_header_index(&headers, &["时间", "注册时间"], "注册时间")?;
        for (row_number, row) in rows.enumerate() {
            let cells: Vec<String> = row.select(&cell_selector).map(normalized_text).collect();
            if cells.iter().all(|cell| cell.is_empty()) {
                continue;
            }
            registrations.push(build_registration(
                &cells,
                None,
                term_index,
                status_index,
                time_index,
                row_number,
            )?);
        }
    }
    Ok(registrations)
}

/// 兼容“个人基本信息——注册信息”表格布局（含学号、姓名、院系、专业、年级、班级列）
fn parse_personal_table(document: &Html) -> Result<Vec<Registration>, AppError> {
    let table_selector = selector("table.jbxxTab")?;
    let table = document
        .select(&table_selector)
        .next()
        .ok_or_else(|| AppError::upstream("注册信息页面缺少 table.jbxxTab，无法定位注册信息"))?;

    let th_selector = selector("thead th")?;
    let chinese_selector = selector("p.ch")?;
    let headers: Vec<String> = table
        .select(&th_selector)
        .map(|cell| header_name(cell, &chinese_selector))
        .collect();
    let term_index = parse_header_index(&headers, &["学期"], "学期")?;
    let status_index = parse_header_index(&headers, &["注册状态", "状态"], "注册状态")?;
    let time_index = parse_header_index(&headers, &["注册时间", "时间"], "注册时间")?;
    let class_index = headers.iter().position(|header| header == "班级");

    let row_selector = selector("tbody tr")?;
    let cell_selector = selector("td")?;
    let mut registrations = Vec::new();
    for (row_number, row) in table.select(&row_selector).enumerate() {
        let cells: Vec<String> = row.select(&cell_selector).map(normalized_text).collect();
        if cells.iter().all(|cell| cell.is_empty()) {
            continue;
        }
        registrations.push(build_registration(
            &cells,
            class_index,
            term_index,
            status_index,
            time_index,
            row_number,
        )?);
    }
    Ok(registrations)
}

fn build_registration(
    cells: &[String],
    class_index: Option<usize>,
    term_index: usize,
    status_index: usize,
    time_index: usize,
    row_number: usize,
) -> Result<Registration, AppError> {
    let term = cell_value(cells, term_index, row_number, "学期")?;
    let status = cell_value(cells, status_index, row_number, "注册状态")?;
    let time_text = cell_value(cells, time_index, row_number, "注册时间")?;
    let class_name = class_index
        .and_then(|index| cells.get(index))
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty());
    let registered_at = if time_text.is_empty() {
        None
    } else {
        Some(time::parse_datetime(&time_text).map_err(|e| {
            AppError::upstream(format!(
                "注册信息记录 {row_number} 的注册时间 `{time_text}` 无效：{e}"
            ))
        })?)
    };
    Ok(Registration {
        term,
        class_name,
        status,
        registered_at,
    })
}

fn parse_header_index(headers: &[String], names: &[&str], label: &str) -> Result<usize, AppError> {
    headers
        .iter()
        .position(|header| names.contains(&header.as_str()))
        .ok_or_else(|| AppError::upstream(format!("注册信息表格缺少「{label}」列")))
}

fn cell_value(
    cells: &[String],
    index: usize,
    row_number: usize,
    name: &str,
) -> Result<String, AppError> {
    cells
        .get(index)
        .map(|value| value.trim().to_owned())
        .ok_or_else(|| AppError::upstream(format!("注册信息第 {row_number} 行缺少「{name}」列")))
}

#[cfg(test)]
mod tests {
    use super::*;

    const TIMELINE_HTML: &str = r##"<div class="myRegStatus"><dl class="statusItem">
        <dt class="time">2001</dt>
        <dd class="info"><div class="season qiuji"><table>
            <tr class="th">
                <td class="t" rowspan="2">秋<br />季</td>
                <td>学号</td><td>姓名</td><td>学期</td><td>状态</td><td>时间</td>
            </tr>
            <tr>
                <td>U000000001</td><td>张三</td><td>2001年秋季</td>
                <td><p class="statusYes"><i class="iconfont">&#xe650;</i>已注册</p></td>
                <td>2001-10-08 00:00:00</td>
            </tr>
        </table></div></dd>
    </dl></div>"##;

    const PERSONAL_HTML: &str = r##"<table class="layui-table jbxxTab">
        <thead><tr>
            <th><p class="ch">学号</p><p class="en">Student NO.</p></th>
            <th><p class="ch">班级</p><p class="en">Class</p></th>
            <th><p class="ch">学期</p><p class="en">Term</p></th>
            <th><p class="ch">注册状态</p><p class="en">State of Register</p></th>
            <th><p class="ch">注册时间</p><p class="en">Time of Register</p></th>
        </tr></thead>
        <tbody><tr>
            <td>U000000001</td>
            <td>示例专业200002班</td>
            <td>2001年秋季</td>
            <td>已注册</td>
            <td>2001-10-08 00:00:00</td>
        </tr></tbody>
    </table>"##;

    #[test]
    fn parses_status_timeline_rows() {
        let rows = parse_registrations(TIMELINE_HTML).expect("解析注册状态");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].term, "2001年秋季");
        assert_eq!(rows[0].class_name, None);
        assert_eq!(rows[0].status, "已注册");
        assert_eq!(
            rows[0].registered_at.expect("注册时间").to_string(),
            "2001-10-08T00:00:00"
        );
    }

    #[test]
    fn parses_personal_table_rows_with_class() {
        let rows = parse_registrations(PERSONAL_HTML).expect("解析个人信息注册表");
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].term, "2001年秋季");
        assert_eq!(rows[0].class_name.as_deref(), Some("示例专业200002班"));
        assert_eq!(rows[0].status, "已注册");
    }

    #[test]
    fn rejects_page_without_registration_table() {
        let err = parse_registrations("<html><body>other</body></html>").expect_err("应失败");
        assert_eq!(err.kind(), crate::error::ErrorKind::Upstream);
    }
}
