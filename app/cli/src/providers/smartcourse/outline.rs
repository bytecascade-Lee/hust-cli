//! smartcourse 章节目录与任务点（只读）

use std::collections::HashMap;
use std::fmt;
use std::time::Duration;

use scraper::{ElementRef, Html, Selector};
use serde::Serialize;
use serde_json::Value;

use super::course::{Course, required_course_attr};
use crate::error::{AppError, ErrorKind};
use crate::providers::html;
use crate::providers::site::SiteClient;

const CHAPTER_TREE_PATH: &str = "/mooc-ans/mycourse/studentstudycourselist";
const STUDY_AJAX_PATH: &str = "/mooc-ans/mycourse/studentstudyAjax";
const CARDS_PATH: &str = "/mooc-ans/knowledge/cards";
const CARDS_VERSION: &str = "2025-0424-1038-4";
const HTML_ACCEPT: &str = "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8";
const CARD_RETRIES: u32 = 3;
const CARD_RETRY_DELAY_MS: u64 = 200;

/// 任务点类型
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskKind {
    Video,
    Document,
    Work,
    Audio,
    Live,
    Other,
}

impl fmt::Display for TaskKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Video => "视频",
            Self::Document => "文档",
            Self::Work => "测验",
            Self::Audio => "音频",
            Self::Live => "直播",
            Self::Other => "其他",
        })
    }
}

/// 课程目录节点（章 / 节 / 知识点）
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ChapterNode {
    /// 知识点 ID（去掉叶子节点的 `cur` 前缀）
    pub id: String,

    /// 节点标题
    pub title: String,

    /// 页面显示的编号（例如 1、1.1）
    pub number: Option<String>,

    /// 层级，从 1 开始
    pub level: u32,

    /// 是否为可抓取任务点的知识点叶子节点
    pub is_leaf: bool,

    /// 未完成任务点数（仅叶子节点，页面未提供时为 None）
    pub unfinished_count: Option<u32>,

    /// 是否已完成（仅叶子节点）
    pub completed: Option<bool>,

    /// 任务点（仅在 `--tasks` 扫描后填充）
    pub tasks: Option<Vec<TaskPoint>>,

    /// 子节点
    pub children: Vec<ChapterNode>,
}

/// 单个任务点（视频 / 文档 / 章节测验等）
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TaskPoint {
    /// 任务点类型
    pub kind: TaskKind,

    /// 任务点名称
    pub name: String,

    /// 任务点 jobid
    pub job_id: Option<String>,

    /// 视频 / 文档对象 ID
    pub object_id: Option<String>,

    /// 章节测验 workid
    pub work_id: Option<String>,

    /// 文件大小（字节）
    pub size_bytes: Option<u64>,

    /// 视频时长（秒）
    pub duration_secs: Option<u32>,

    /// 视频已观看毫秒数（playTime）
    pub played_ms: Option<u64>,

    /// 是否已通过（isPassed；页面未提供时为 None）
    pub completed: Option<bool>,
}

/// 查询课程章节目录树
pub async fn fetch_chapters(
    site: &mut SiteClient<'_>,
    course: &Course,
) -> Result<Vec<ChapterNode>, AppError> {
    let course_id = course_id_of(course)?;
    let class_id = required_course_attr(course, course.class_id.as_deref(), "班级 ID")?;
    let person_id = required_course_attr(course, course.person_id.as_deref(), "个人标识")?;
    let query = [
        ("courseId", course_id),
        ("chapterId", "0"),
        ("clazzid", class_id),
        ("cpi", person_id),
        ("mooc2", "1"),
    ];
    let referer = site.referer("/fyportal-smartcourse/wfw/courselist/course3");
    let headers = [("Accept", HTML_ACCEPT), ("Referer", referer.as_str())];
    let html = site.get_text(CHAPTER_TREE_PATH, &query, &headers).await?;
    parse_chapter_tree(&html)
}

/// 抓取单个知识点下所有卡片的任务点
pub async fn fetch_leaf_tasks(
    site: &mut SiteClient<'_>,
    course: &Course,
    knowledge_id: &str,
) -> Result<Vec<TaskPoint>, AppError> {
    let course_id = course_id_of(course)?;
    let class_id = required_course_attr(course, course.class_id.as_deref(), "班级 ID")?;
    let person_id = required_course_attr(course, course.person_id.as_deref(), "个人标识")?;

    let study_referer = site.referer("/mooc-ans/mycourse/studentstudy");
    let headers = [("Accept", HTML_ACCEPT), ("Referer", study_referer.as_str())];
    let ajax_query = [
        ("courseId", course_id),
        ("clazzid", class_id),
        ("chapterId", knowledge_id),
        ("cpi", person_id),
        ("verificationcode", ""),
        ("mooc2", "1"),
        ("toComputer", "false"),
        ("microTopicId", "0"),
        ("editorPreview", "0"),
        ("isPreviewVideo", "false"),
        ("videoWidth", "0"),
        ("videoHeight", "0"),
        ("targetVideoJobId", ""),
        ("cardIndex", "0"),
        ("ut", "s"),
    ];
    let ajax_html = site
        .get_text(STUDY_AJAX_PATH, &ajax_query, &headers)
        .await?;
    let card_count = parse_card_count(&ajax_html)?;

    let mut tasks = Vec::new();
    for num in 0..card_count {
        let num_text = num.to_string();
        let cards_query = [
            ("clazzid", class_id),
            ("courseid", course_id),
            ("knowledgeid", knowledge_id),
            ("num", num_text.as_str()),
            ("ut", "s"),
            ("cpi", person_id),
            ("v", CARDS_VERSION),
            ("mooc2", "1"),
            ("isMicroCourse", "false"),
            ("editorPreview", "0"),
            ("crossId", ""),
        ];
        if let Some(marg) = fetch_card_marg(site, &cards_query, knowledge_id, num).await? {
            tasks.extend(parse_attachments(&marg));
        }
    }
    Ok(tasks)
}

/// 收集所有知识点叶子节点的 ID（按文档顺序）
pub fn leaf_ids(chapters: &[ChapterNode]) -> Vec<String> {
    fn walk(nodes: &[ChapterNode], out: &mut Vec<String>) {
        for node in nodes {
            if node.is_leaf {
                out.push(node.id.clone());
            }
            walk(&node.children, out);
        }
    }
    let mut out = Vec::new();
    walk(chapters, &mut out);
    out
}

/// 把抓取到的任务点挂到对应知识点叶子节点上
pub fn attach_tasks(chapters: &mut [ChapterNode], tasks: &HashMap<String, Vec<TaskPoint>>) {
    for node in chapters {
        if node.is_leaf
            && let Some(found) = tasks.get(&node.id)
        {
            node.tasks = Some(found.clone());
        }
        attach_tasks(&mut node.children, tasks);
    }
}

fn course_id_of(course: &Course) -> Result<&str, AppError> {
    required_course_attr(
        course,
        (!course.course_id.trim().is_empty()).then_some(course.course_id.as_str()),
        "课程 ID",
    )
}

async fn fetch_card_marg(
    site: &mut SiteClient<'_>,
    query: &[(&str, &str)],
    knowledge_id: &str,
    num: u32,
) -> Result<Option<Value>, AppError> {
    let mut last_error = None;
    for attempt in 1..=CARD_RETRIES {
        match site
            .get_text(CARDS_PATH, query, &[("Accept", HTML_ACCEPT)])
            .await
        {
            Ok(html) => match extract_marg(&html)? {
                Some(value) => return Ok(Some(value)),
                None => {
                    last_error = Some(AppError::upstream(format!(
                        "smartcourse 卡片页缺少 mArg（知识点 {knowledge_id} 第 {} 张卡片）",
                        num + 1
                    )));
                }
            },
            Err(error) => {
                if matches!(
                    error.kind(),
                    ErrorKind::AuthRequired | ErrorKind::InteractiveRequired | ErrorKind::Usage
                ) {
                    return Err(error);
                }
                last_error = Some(error);
            }
        }
        if attempt < CARD_RETRIES {
            tokio::time::sleep(Duration::from_millis(
                CARD_RETRY_DELAY_MS * u64::from(attempt),
            ))
            .await;
        }
    }
    Err(last_error.unwrap_or_else(|| AppError::upstream("smartcourse 卡片页抓取失败")))
}

/// 解析章节目录树 HTML
pub fn parse_chapter_tree(html: &str) -> Result<Vec<ChapterNode>, AppError> {
    let document = Html::parse_document(html);
    let parser = TreeParser::new()?;
    let root = document
        .select(&parser.ul)
        .find(|ul| ul.select(&parser.select).next().is_some())
        .or_else(|| document.select(&parser.ul).next());
    match root {
        Some(root) => parser.parse_children(root, 1),
        None => Ok(Vec::new()),
    }
}

struct TreeParser {
    select: Selector,
    ul: Selector,
    title: Selector,
    number: Selector,
    unfinished: Selector,
    pending_mark: Selector,
}

impl TreeParser {
    fn new() -> Result<Self, AppError> {
        let context = "smartcourse 章节目录";
        Ok(Self {
            select: html::selector("div.posCatalog_select", context)?,
            ul: html::selector("ul", context)?,
            title: html::selector("span.posCatalog_name, span.posCatalog_title", context)?,
            number: html::selector("em.posCatalog_sbar", context)?,
            unfinished: html::selector("input.jobUnfinishCount", context)?,
            pending_mark: html::selector("span.orangeNew", context)?,
        })
    }

    fn parse_children(&self, ul: ElementRef<'_>, level: u32) -> Result<Vec<ChapterNode>, AppError> {
        let mut nodes = Vec::new();
        for child in ul.children().filter_map(ElementRef::wrap) {
            if child.value().name() != "li" {
                continue;
            }
            if let Some(node) = self.parse_node(child, level)? {
                nodes.push(node);
            }
        }
        Ok(nodes)
    }

    fn parse_node(&self, li: ElementRef<'_>, level: u32) -> Result<Option<ChapterNode>, AppError> {
        let Some(div) = li
            .children()
            .filter_map(ElementRef::wrap)
            .find(|child| has_class(*child, "posCatalog_select"))
        else {
            return Ok(None);
        };
        let Some(raw_id) = div
            .value()
            .attr("id")
            .map(str::trim)
            .filter(|id| !id.is_empty())
        else {
            return Ok(None);
        };
        let is_leaf = raw_id.starts_with("cur");
        let id = raw_id.strip_prefix("cur").unwrap_or(raw_id).to_owned();
        if id.is_empty() {
            return Ok(None);
        }

        let title = div
            .select(&self.title)
            .next()
            .map(|element| {
                element
                    .value()
                    .attr("title")
                    .map(str::trim)
                    .filter(|title| !title.is_empty())
                    .map(str::to_owned)
                    .unwrap_or_else(|| html::normalized_text(element))
            })
            .unwrap_or_default();
        let number = div
            .select(&self.number)
            .next()
            .map(html::normalized_text)
            .filter(|number| !number.is_empty());
        let unfinished_count = if is_leaf {
            self.unfinished_count(div)
        } else {
            None
        };
        let completed = unfinished_count.map(|count| count == 0);

        let children = li
            .children()
            .filter_map(ElementRef::wrap)
            .find(|child| has_class(*child, "posCatalog_level"))
            .and_then(|level_div| level_div.select(&self.ul).next())
            .map(|ul| self.parse_children(ul, level + 1))
            .transpose()?
            .unwrap_or_default();

        Ok(Some(ChapterNode {
            id,
            title,
            number,
            level,
            is_leaf,
            unfinished_count,
            completed,
            tasks: None,
            children,
        }))
    }

    fn unfinished_count(&self, div: ElementRef<'_>) -> Option<u32> {
        div.select(&self.unfinished)
            .next()
            .and_then(|input| input.value().attr("value"))
            .and_then(|value| value.trim().parse::<u32>().ok())
            .or_else(|| {
                div.select(&self.pending_mark)
                    .next()
                    .map(html::normalized_text)
                    .and_then(|text| text.trim().parse::<u32>().ok())
            })
    }
}

fn has_class(element: ElementRef<'_>, class: &str) -> bool {
    element.value().classes().any(|name| name == class)
}

/// 从 `studentstudyAjax` 页面解析卡片数量
fn parse_card_count(html: &str) -> Result<u32, AppError> {
    let document = Html::parse_document(html);
    let context = "smartcourse 课程卡片页";
    let count_selector = html::selector("#cardcount", context)?;
    if let Some(value) = document
        .select(&count_selector)
        .next()
        .and_then(|input| input.value().attr("value"))
        .and_then(|value| value.trim().parse::<u32>().ok())
    {
        return Ok(value);
    }
    let tab_selector = html::selector("ul.prev_ul li", context)?;
    let tabs = document.select(&tab_selector).count();
    if tabs == 0 {
        Ok(1)
    } else {
        Ok(u32::try_from(tabs).unwrap_or(u32::MAX))
    }
}

/// 从卡片页 HTML 中提取最后一个 `mArg = {...}` JSON
fn extract_marg(html: &str) -> Result<Option<Value>, AppError> {
    let bytes = html.as_bytes();
    let marker = "mArg";
    let mut search_from = 0usize;
    let mut raw = None;
    while search_from < html.len() {
        let Some(relative) = html[search_from..].find(marker) else {
            break;
        };
        let marker_start = search_from + relative;
        let mut index = marker_start + marker.len();
        while index < bytes.len() && bytes[index].is_ascii_whitespace() {
            index += 1;
        }
        if index < bytes.len() && bytes[index] == b'=' {
            index += 1;
            while index < bytes.len() && bytes[index].is_ascii_whitespace() {
                index += 1;
            }
            if index < bytes.len() && bytes[index] == b'{' {
                let end = find_object_end(bytes, index)
                    .ok_or_else(|| AppError::upstream("smartcourse 卡片页 mArg 括号不配平"))?;
                raw = Some(&html[index..=end]);
                search_from = end + 1;
                continue;
            }
        }
        search_from = marker_start + marker.len();
    }
    let Some(raw) = raw else {
        return Ok(None);
    };
    let value = serde_json::from_str(raw).map_err(|error| {
        AppError::upstream(format!("smartcourse 卡片页 mArg 解析失败：{error}"))
    })?;
    Ok(Some(value))
}

fn find_object_end(bytes: &[u8], start: usize) -> Option<usize> {
    let mut depth = 0usize;
    let mut in_string = false;
    let mut escaped = false;
    for (offset, &byte) in bytes[start..].iter().enumerate() {
        if in_string {
            if escaped {
                escaped = false;
            } else if byte == b'\\' {
                escaped = true;
            } else if byte == b'"' {
                in_string = false;
            }
            continue;
        }
        match byte {
            b'"' => in_string = true,
            b'{' => depth += 1,
            b'}' => {
                depth = depth.checked_sub(1)?;
                if depth == 0 {
                    return Some(start + offset);
                }
            }
            _ => {}
        }
    }
    None
}

fn parse_attachments(marg: &Value) -> Vec<TaskPoint> {
    marg.get("attachments")
        .and_then(Value::as_array)
        .map(|items| items.iter().map(parse_attachment).collect())
        .unwrap_or_default()
}

fn parse_attachment(raw: &Value) -> TaskPoint {
    let property = raw.get("property").unwrap_or(&Value::Null);
    let source_type = string_field(raw, &["type"]).unwrap_or_default();
    let module = string_field(property, &["module"]).unwrap_or_default();
    let name = string_field(property, &["name", "title"]).unwrap_or_default();
    let job_id = string_field(raw, &["jobid"]).or_else(|| string_field(property, &["jobid"]));
    let object_id = string_field(raw, &["objectId", "objectid"])
        .or_else(|| string_field(property, &["objectid", "objectId"]));
    let work_id = string_field(property, &["workid", "workId"])
        .or_else(|| string_field(raw, &["workid", "workId"]));
    let size_bytes = u64_field(property, &["size"]);
    let duration_secs =
        u64_field(raw, &["attDuration"]).and_then(|value| u32::try_from(value).ok());
    let played_ms = u64_field(raw, &["playTime"]);
    let completed = bool_field(raw, "isPassed");
    TaskPoint {
        kind: task_kind(&source_type, &module),
        name,
        job_id,
        object_id,
        work_id,
        size_bytes,
        duration_secs,
        played_ms,
        completed,
    }
}

fn task_kind(source_type: &str, module: &str) -> TaskKind {
    match source_type {
        "video" => TaskKind::Video,
        "document" => TaskKind::Document,
        "workid" | "work" => TaskKind::Work,
        "audio" | "insertaudio" => TaskKind::Audio,
        "live" | "insertlive" => TaskKind::Live,
        _ => match module {
            "insertvideo" => TaskKind::Video,
            "insertdoc" => TaskKind::Document,
            "work" => TaskKind::Work,
            "insertaudio" => TaskKind::Audio,
            "insertlive" => TaskKind::Live,
            _ => TaskKind::Other,
        },
    }
}

fn string_field(value: &Value, keys: &[&str]) -> Option<String> {
    keys.iter().find_map(|key| {
        let item = value.get(*key)?;
        match item {
            Value::String(text) => {
                let trimmed = text.trim();
                (!trimmed.is_empty()).then(|| trimmed.to_owned())
            }
            Value::Number(number) => Some(number.to_string()),
            _ => None,
        }
    })
}

fn u64_field(value: &Value, keys: &[&str]) -> Option<u64> {
    keys.iter().find_map(|key| {
        let item = value.get(*key)?;
        match item {
            Value::Number(number) => number.as_u64().or_else(|| {
                number
                    .as_f64()
                    .filter(|number| number.is_finite() && *number >= 0.0)
                    .map(|number| number.round() as u64)
            }),
            Value::String(text) => text.trim().parse::<u64>().ok(),
            _ => None,
        }
    })
}

fn bool_field(value: &Value, key: &str) -> Option<bool> {
    match value.get(key)? {
        Value::Bool(flag) => Some(*flag),
        Value::String(text) => match text.trim().to_ascii_lowercase().as_str() {
            "true" | "1" => Some(true),
            "false" | "0" => Some(false),
            _ => None,
        },
        Value::Number(number) => number.as_u64().map(|number| number != 0),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const TREE_HTML: &str = r#"
    <ul>
      <li>
        <div class="posCatalog_select firstLayer" id="100">
          <span class="posCatalog_title" title="第一章"><em class="posCatalog_sbar">1</em> 第一章</span>
        </div>
        <div class="posCatalog_level">
          <ul>
            <li>
              <div class="posCatalog_select" id="cur101">
                <span class="posCatalog_name" title="基本概念"><em class="posCatalog_sbar">1.1</em> 基本概念</span>
                <input type="hidden" value="3" class="jobUnfinishCount"/>
                <span class="catalog_points_yi"><span class="orangeNew">3</span></span>
              </div>
            </li>
            <li>
              <div class="posCatalog_select" id="cur102">
                <span class="posCatalog_name" title="已完成小节"><em class="posCatalog_sbar">1.2</em> 已完成小节</span>
                <span class="catalog_points_yi"><span class="orangeNew">0</span></span>
              </div>
            </li>
          </ul>
        </div>
      </li>
    </ul>"#;

    const MARG_HTML: &str = r#"
    <script>
      mArg = "";
      mArg = {"attachments":[
        {"type":"video","jobid":"j1","objectId":"o1","isPassed":false,"attDuration":821,"playTime":120500,
         "property":{"module":"insertvideo","name":"lesson.mp4","title":"视频","size":244039903,"objectid":"o1"}},
        {"type":"document","jobid":"j2","jtoken":"secret","property":{"module":"insertdoc","name":"doc.pdf","size":102400}},
        {"type":"workid","property":{"module":"work","workid":"w1","name":"章节测验"}}
      ]};
    </script>"#;

    #[test]
    fn parses_nested_chapter_tree() {
        let tree = parse_chapter_tree(TREE_HTML).expect("解析章节目录");
        assert_eq!(tree.len(), 1);
        assert_eq!(tree[0].id, "100");
        assert!(!tree[0].is_leaf);
        assert_eq!(tree[0].children.len(), 2);
        assert_eq!(tree[0].children[0].id, "101");
        assert_eq!(tree[0].children[0].level, 2);
        assert_eq!(tree[0].children[0].unfinished_count, Some(3));
        assert_eq!(tree[0].children[0].completed, Some(false));
        assert_eq!(tree[0].children[1].unfinished_count, Some(0));
        assert_eq!(tree[0].children[1].completed, Some(true));
        assert_eq!(leaf_ids(&tree), vec!["101", "102"]);
    }

    #[test]
    fn parses_card_count_and_tabs_fallback() {
        let html = r#"<input id="cardcount" type="hidden" value="2">"#;
        assert_eq!(parse_card_count(html).expect("卡片数"), 2);
        let tabs = r#"<ul class="prev_ul"><li></li><li></li><li></li></ul>"#;
        assert_eq!(parse_card_count(tabs).expect("卡片页签数"), 3);
        assert_eq!(parse_card_count("<div></div>").expect("默认卡片数"), 1);
    }

    #[test]
    fn extracts_last_marg_and_parses_attachments() {
        let marg = extract_marg(MARG_HTML)
            .expect("解析 mArg")
            .expect("存在 mArg");
        let tasks = parse_attachments(&marg);
        assert_eq!(tasks.len(), 3);
        assert_eq!(tasks[0].kind, TaskKind::Video);
        assert_eq!(tasks[0].name, "lesson.mp4");
        assert_eq!(tasks[0].job_id.as_deref(), Some("j1"));
        assert_eq!(tasks[0].object_id.as_deref(), Some("o1"));
        assert_eq!(tasks[0].size_bytes, Some(244039903));
        assert_eq!(tasks[0].duration_secs, Some(821));
        assert_eq!(tasks[0].played_ms, Some(120500));
        assert_eq!(tasks[0].completed, Some(false));
        assert_eq!(tasks[1].kind, TaskKind::Document);
        assert_eq!(tasks[1].completed, None);
        assert_eq!(tasks[2].kind, TaskKind::Work);
        assert_eq!(tasks[2].work_id.as_deref(), Some("w1"));
    }

    #[test]
    fn missing_marg_returns_none() {
        assert!(
            extract_marg("<html><body></body></html>")
                .expect("无 mArg")
                .is_none()
        );
    }

    #[test]
    fn attaches_tasks_to_matching_leaf() {
        let mut tree = parse_chapter_tree(TREE_HTML).expect("解析章节目录");
        let mut tasks = HashMap::new();
        tasks.insert(
            "101".to_owned(),
            vec![TaskPoint {
                kind: TaskKind::Video,
                name: "lesson.mp4".to_owned(),
                job_id: None,
                object_id: None,
                work_id: None,
                size_bytes: None,
                duration_secs: Some(60),
                played_ms: None,
                completed: Some(true),
            }],
        );
        attach_tasks(&mut tree, &tasks);
        assert_eq!(tree[0].children[0].tasks.as_ref().map(Vec::len), Some(1));
        assert!(tree[0].children[1].tasks.is_none());
    }
}
