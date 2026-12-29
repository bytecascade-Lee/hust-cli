//! lib.hust.edu.cn 图书馆借阅信息（当前借阅与历史借阅）

use jiff::civil::Date;
use scraper::Html;
use serde::Deserialize;

use crate::auth::library::{CAS_SERVICE_LOGIN_URL, LIBRARY_BASE_URL};
use crate::common::time;
use crate::error::AppError;
use crate::providers::html;
use crate::providers::site::{AuthFailurePolicy, HtmlAuth, SiteAuth, SiteClient, SiteSpec};
use crate::state::cookies::CookieJar;
use crate::state::http::HttpClient;

const LOAN_PAGE_PATH: &str = "/user/loan";
const CURRENT_BORROW_PATH: &str = "/api/v1/user/getCurrentBorrowList";
const HISTORY_BORROW_PATH: &str = "/api/v1/user/GetHistoryBorrowList";
const HTML_ACCEPT: &str = "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8";
const JSON_ACCEPT: &str = "application/json, text/plain, */*";

/// 图书馆登录页标记
const LOGIN_PAGE_MARKERS: &[&str] = &["pass.hust.edu.cn/cas/login", "统一身份认证系统"];

/// 单条借阅记录
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BorrowedBook {
    /// 题名
    pub title: String,

    /// 索书号
    pub call_no: Option<String>,

    /// 馆藏地
    pub location: Option<String>,

    /// 借出日期
    pub borrow_date: Option<Date>,

    /// 应还日期
    pub due_date: Option<Date>,

    /// 归还日期（当前借阅为空）
    pub return_date: Option<Date>,

    /// 续借次数
    pub renew_count: u32,
}

/// 当前借阅情况
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CurrentBorrowing {
    pub books: Vec<BorrowedBook>,

    /// 借阅上限
    pub borrow_limit: Option<u32>,
}

/// 历史借阅情况
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BorrowHistory {
    pub books: Vec<BorrowedBook>,
}

/// 创建图书馆站点客户端
pub fn site<'a>(client: &'a HttpClient, jar: &'a mut CookieJar) -> SiteClient<'a> {
    site_with(client, jar, LIBRARY_BASE_URL, CAS_SERVICE_LOGIN_URL)
}

/// 创建指定地址的图书馆站点客户端，供测试与自定义入口使用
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
            "图书馆",
            base_url,
            cas_login_url,
            SiteAuth::Library,
            AuthFailurePolicy {
                html: HtmlAuth::Contains(LOGIN_PAGE_MARKERS),
                empty: false,
            },
        ),
    )
}

/// 查询当前借阅情况
pub async fn fetch_current(site: &mut SiteClient<'_>) -> Result<CurrentBorrowing, AppError> {
    let context = fetch_user_context(site).await?;
    let query = serde_json::json!({
        "UserID": context.user_id,
        "UserKey": context.user_key,
        "SortField": "",
        "SortType": "",
    })
    .to_string();
    let cache_buster = cache_buster();
    let response: LibraryResponse<RawCurrentResult> = site
        .get_json(
            CURRENT_BORROW_PATH,
            &[("t", cache_buster.as_str()), ("query", query.as_str())],
            &[("Accept", JSON_ACCEPT)],
        )
        .await?;
    parse_current_response(response)
}

/// 查询指定页的历史借阅情况
pub async fn fetch_history(
    site: &mut SiteClient<'_>,
    page: u32,
) -> Result<BorrowHistory, AppError> {
    let context = fetch_user_context(site).await?;
    let query = serde_json::json!({
        "UserID": context.user_id,
        "UserKey": context.user_key,
        "PageIndex": page,
        "SortField": "",
        "SortType": "",
    })
    .to_string();
    let cache_buster = cache_buster();
    let response: LibraryResponse<RawHistoryResult> = site
        .get_json(
            HISTORY_BORROW_PATH,
            &[("t", cache_buster.as_str()), ("query", query.as_str())],
            &[("Accept", JSON_ACCEPT)],
        )
        .await?;
    parse_history_response(response)
}

fn cache_buster() -> String {
    let nanos = time::now().as_nanosecond();
    format!("{:.15}", nanos as f64 / 1e15)
}

struct UserContext {
    user_id: String,
    user_key: String,
}

async fn fetch_user_context(site: &mut SiteClient<'_>) -> Result<UserContext, AppError> {
    let html = site
        .get_text(LOAN_PAGE_PATH, &[], &[("Accept", HTML_ACCEPT)])
        .await?;
    parse_user_context(&html)
}

fn hidden_value(document: &Html, id: &str) -> Result<String, AppError> {
    let expr = format!("input#{id}");
    let selector = html::selector(&expr, "图书馆页面")?;
    document
        .select(&selector)
        .next()
        .and_then(|element| element.value().attr("value"))
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_owned)
        .ok_or_else(|| AppError::upstream(format!("图书馆页面缺少 #{id} 隐藏字段")))
}

fn parse_user_context(html: &str) -> Result<UserContext, AppError> {
    let document = Html::parse_document(html);
    Ok(UserContext {
        user_id: hidden_value(&document, "hfldUserId")?,
        user_key: hidden_value(&document, "hfldUserKey")?,
    })
}

#[derive(Debug, Deserialize)]
struct RawBook {
    #[serde(default)]
    title: String,

    #[serde(default, rename = "callNo")]
    call_no: Option<String>,

    #[serde(default, rename = "libraryLocation")]
    location: Option<String>,

    #[serde(default, rename = "borrowTime")]
    borrow_time: Option<String>,

    #[serde(default, rename = "shouldReturnTime")]
    due_time: Option<String>,

    #[serde(default, rename = "returnTime")]
    return_time: Option<String>,

    #[serde(default, rename = "renewCount")]
    renew_count: u32,
}

#[derive(Debug, Deserialize)]
struct RawCurrentResult {
    #[serde(default, rename = "borrowBookList")]
    borrow_book_list: Vec<RawBook>,

    #[serde(default, rename = "borrowLimitCount")]
    borrow_limit_count: Option<u32>,
}

#[derive(Debug, Deserialize)]
struct RawHistoryResult {
    #[serde(default, rename = "borrowBookList")]
    borrow_book_list: Vec<RawBook>,
}

#[derive(Debug, Deserialize)]
struct LibraryResponse<T> {
    #[serde(default)]
    code: i32,

    #[serde(default)]
    info: Option<String>,

    result: Option<T>,
}

fn check_response<T>(response: LibraryResponse<T>, context: &str) -> Result<Option<T>, AppError> {
    if response.code != 200 {
        let message = response
            .info
            .filter(|text| !text.trim().is_empty())
            .unwrap_or_else(|| "未知错误".to_owned());
        return Err(AppError::upstream(format!(
            "图书馆{context}接口返回业务码 {}：{message}",
            response.code
        )));
    }
    Ok(response.result)
}

fn parse_current_response(
    response: LibraryResponse<RawCurrentResult>,
) -> Result<CurrentBorrowing, AppError> {
    let Some(result) = check_response(response, "当前借阅")? else {
        return Ok(CurrentBorrowing {
            books: Vec::new(),
            borrow_limit: None,
        });
    };
    let books = parse_books(result.borrow_book_list)?;
    Ok(CurrentBorrowing {
        books,
        borrow_limit: result.borrow_limit_count,
    })
}

fn parse_history_response(
    response: LibraryResponse<RawHistoryResult>,
) -> Result<BorrowHistory, AppError> {
    let Some(result) = check_response(response, "历史借阅")? else {
        return Ok(BorrowHistory { books: Vec::new() });
    };
    let books = parse_books(result.borrow_book_list)?;
    Ok(BorrowHistory { books })
}

fn parse_books(raw: Vec<RawBook>) -> Result<Vec<BorrowedBook>, AppError> {
    raw.into_iter()
        .enumerate()
        .map(|(index, book)| {
            let borrow_date = parse_optional_date(book.borrow_time.as_deref(), index, "借出日期")?;
            let due_date = parse_optional_date(book.due_time.as_deref(), index, "应还日期")?;
            let return_date = parse_optional_date(book.return_time.as_deref(), index, "归还日期")?;
            Ok(BorrowedBook {
                title: book.title.trim().to_owned(),
                call_no: clean_optional(book.call_no),
                location: clean_optional(book.location),
                borrow_date,
                due_date,
                return_date,
                renew_count: book.renew_count,
            })
        })
        .collect()
}

fn clean_optional(value: Option<String>) -> Option<String> {
    value
        .map(|text| text.trim().to_owned())
        .filter(|text| !text.is_empty())
}

fn parse_optional_date(
    value: Option<&str>,
    index: usize,
    label: &str,
) -> Result<Option<Date>, AppError> {
    let Some(text) = value.map(str::trim).filter(|text| !text.is_empty()) else {
        return Ok(None);
    };
    time::parse_date(text).map(Some).map_err(|e| {
        AppError::upstream(format!(
            "图书馆借阅记录 {index} 的{label} `{text}` 无效：{e}"
        ))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_user_context_from_hidden_fields() {
        let html = r#"<input id="hfldUserId" value="U000000001" />
            <input id="hfldUserKey" value="2_67_U000000001_1" />"#;
        let context = parse_user_context(html).expect("解析用户标识");
        assert_eq!(context.user_id, "U000000001");
        assert_eq!(context.user_key, "2_67_U000000001_1");
    }

    #[test]
    fn parses_current_books_and_optional_dates() {
        let raw: LibraryResponse<RawCurrentResult> = serde_json::from_str(
            r#"{"code":200,"result":{"borrowBookList":[{"title":"示例图书","callNo":"TP1","libraryLocation":"示例馆","borrowTime":"2001-12-27","shouldReturnTime":"2002-03-02","returnTime":"","renewCount":1}],"borrowLimitCount":20}}"#,
        )
        .expect("解析当前借阅");
        let current = parse_current_response(raw).expect("解析当前借阅结果");
        assert_eq!(current.borrow_limit, Some(20));
        assert_eq!(current.books.len(), 1);
        assert_eq!(current.books[0].title, "示例图书");
        assert_eq!(
            current.books[0]
                .borrow_date
                .map(|d| d.to_string())
                .as_deref(),
            Some("2001-12-27")
        );
        assert_eq!(current.books[0].return_date, None);
    }

    #[test]
    fn parses_empty_history_when_result_is_null() {
        let raw: LibraryResponse<RawHistoryResult> = serde_json::from_str(
            r#"{"status":200,"code":200,"info":"ok","result":null,"count":0,"page":1,"logInfo":null}"#,
        )
        .expect("解析空历史借阅");
        let history = parse_history_response(raw).expect("空历史借阅不应报错");
        assert!(history.books.is_empty());
    }

    #[test]
    fn parses_empty_current_when_result_is_null() {
        let raw: LibraryResponse<RawCurrentResult> =
            serde_json::from_str(r#"{"code":200,"result":null}"#).expect("解析空当前借阅");
        let current = parse_current_response(raw).expect("空当前借阅不应报错");
        assert!(current.books.is_empty());
        assert_eq!(current.borrow_limit, None);
    }

    #[test]
    fn rejects_non_success_business_code() {
        let raw: LibraryResponse<RawCurrentResult> =
            serde_json::from_str(r#"{"code":401,"info":"未登录"}"#).expect("解析错误响应");
        let err = parse_current_response(raw).expect_err("应失败");
        assert_eq!(err.kind(), crate::error::ErrorKind::Upstream);
    }
}
