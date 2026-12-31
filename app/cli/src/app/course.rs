//! course 命令处理

use std::collections::HashMap;
use std::path::Path;

use serde::Serialize;
use tokio::task::JoinSet;

use crate::app::format;
use crate::app::session::Session;
use crate::auth::smartcourse::{CAS_SERVICE_LOGIN_URL, SMARTCOURSE_BASE_URL};
use crate::cli::course::{CourseArgs, CourseCommand, CourseOutlineArgs};
use crate::error::AppError;
use crate::output::{Hint, HintLevel, Output, Table, Type};
use crate::providers::mhub;
use crate::providers::mhub::school_course::{self, CourseSchedule, SchoolCourse};
use crate::providers::smartcourse;
use crate::providers::smartcourse::course::{
    self, Course, CourseList, CourseSemester, StudyProgress,
};
use crate::providers::smartcourse::outline::{self, ChapterNode, TaskKind, TaskPoint};

/// 学期
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CourseSemesterData {
    pub section_id: String,
    pub code: String,
    pub name: String,
}

impl From<&CourseSemester> for CourseSemesterData {
    fn from(semester: &CourseSemester) -> Self {
        Self {
            section_id: semester.section_id.clone(),
            code: semester.code.to_string(),
            name: semester.name.clone(),
        }
    }
}

/// 课程学习进度
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StudyProgressData {
    pub percent: u32,
    pub job_count: u32,
    pub finish_job_count: u32,
}

impl From<&StudyProgress> for StudyProgressData {
    fn from(progress: &StudyProgress) -> Self {
        Self {
            percent: progress.percent,
            job_count: progress.job_count,
            finish_job_count: progress.finish_job_count,
        }
    }
}

/// 我学的课
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StudyCourseData {
    pub name: String,
    pub course_id: String,
    pub class_id: Option<String>,
    pub person_id: Option<String>,
    pub credits: Option<String>,
    pub hours: Option<u32>,
    pub progress: Option<StudyProgressData>,
}

impl StudyCourseData {
    fn new(course: &Course, progress: Option<&StudyProgress>) -> Self {
        Self {
            name: course.name.clone(),
            course_id: course.course_id.clone(),
            class_id: course.class_id.clone(),
            person_id: course.person_id.clone(),
            credits: course.credits.map(|credits| credits.to_string()),
            hours: course.hours,
            progress: progress.map(StudyProgressData::from),
        }
    }
}

/// 我学的课列表
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct StudyCoursesData {
    pub semester: CourseSemesterData,
    pub courses: Vec<StudyCourseData>,
}

impl StudyCoursesData {
    fn new(list: &CourseList, progress: &[Option<StudyProgress>]) -> Self {
        Self {
            semester: CourseSemesterData::from(&list.semester),
            courses: list
                .courses
                .iter()
                .enumerate()
                .map(|(index, course)| {
                    StudyCourseData::new(course, progress.get(index).and_then(Option::as_ref))
                })
                .collect(),
        }
    }
}

impl From<&CourseList> for StudyCoursesData {
    fn from(list: &CourseList) -> Self {
        Self::new(list, &[])
    }
}

/// 课程上课安排
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CourseScheduleData {
    pub teacher: Option<String>,
    pub weekday: Option<String>,
    pub classroom: Option<String>,
    pub start_week: Option<u32>,
    pub end_week: Option<u32>,
    pub start_period: Option<u32>,
    pub end_period: Option<u32>,
}

impl From<&CourseSchedule> for CourseScheduleData {
    fn from(schedule: &CourseSchedule) -> Self {
        Self {
            teacher: schedule.teacher.clone(),
            weekday: schedule.weekday.clone(),
            classroom: schedule.classroom.clone(),
            start_week: schedule.start_week,
            end_week: schedule.end_week,
            start_period: schedule.start_period,
            end_period: schedule.end_period,
        }
    }
}

/// 全校课程
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SchoolCourseData {
    pub name: String,
    pub code: String,
    pub class_name: String,
    pub schedules: Vec<CourseScheduleData>,
}

impl From<&SchoolCourse> for SchoolCourseData {
    fn from(course: &SchoolCourse) -> Self {
        Self {
            name: course.name.clone(),
            code: course.code.clone(),
            class_name: course.class_name.clone(),
            schedules: course
                .schedules
                .iter()
                .map(CourseScheduleData::from)
                .collect(),
        }
    }
}

/// 全校课程列表
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SchoolCoursesData {
    pub keyword: String,
    pub courses: Vec<SchoolCourseData>,
}

/// 课程目录中的课程信息
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OutlineCourseData {
    pub name: String,
    pub course_id: String,
    pub class_id: Option<String>,
    pub person_id: Option<String>,
    pub credits: Option<String>,
    pub hours: Option<u32>,
}

impl From<&Course> for OutlineCourseData {
    fn from(course: &Course) -> Self {
        Self {
            name: course.name.clone(),
            course_id: course.course_id.clone(),
            class_id: course.class_id.clone(),
            person_id: course.person_id.clone(),
            credits: course.credits.map(|credits| credits.to_string()),
            hours: course.hours,
        }
    }
}

/// 课程任务点
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct OutlineTaskData {
    pub kind: TaskKind,
    pub name: String,
    pub job_id: Option<String>,
    pub object_id: Option<String>,
    pub work_id: Option<String>,
    pub size_bytes: Option<u64>,
    pub duration_secs: Option<u32>,
    pub played_ms: Option<u64>,
    pub completed: Option<bool>,
}

impl From<&TaskPoint> for OutlineTaskData {
    fn from(task: &TaskPoint) -> Self {
        Self {
            kind: task.kind,
            name: task.name.clone(),
            job_id: task.job_id.clone(),
            object_id: task.object_id.clone(),
            work_id: task.work_id.clone(),
            size_bytes: task.size_bytes,
            duration_secs: task.duration_secs,
            played_ms: task.played_ms,
            completed: task.completed,
        }
    }
}

/// 课程目录节点
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ChapterData {
    pub id: String,
    pub title: String,
    pub number: Option<String>,
    pub level: u32,
    pub is_leaf: bool,
    pub unfinished_count: Option<u32>,
    pub completed: Option<bool>,
    pub tasks: Option<Vec<OutlineTaskData>>,
    pub children: Vec<ChapterData>,
}

impl From<&ChapterNode> for ChapterData {
    fn from(node: &ChapterNode) -> Self {
        Self {
            id: node.id.clone(),
            title: node.title.clone(),
            number: node.number.clone(),
            level: node.level,
            is_leaf: node.is_leaf,
            unfinished_count: node.unfinished_count,
            completed: node.completed,
            tasks: node
                .tasks
                .as_ref()
                .map(|tasks| tasks.iter().map(OutlineTaskData::from).collect()),
            children: node.children.iter().map(ChapterData::from).collect(),
        }
    }
}

/// 课程目录汇总
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Default)]
pub struct CourseOutlineSummary {
    pub chapters: u32,
    pub knowledge_points: u32,
    pub unfinished_count: u32,
    pub task_count: u32,
    pub completed_task_count: u32,
    pub incomplete_task_count: u32,
    pub unknown_task_count: u32,
    pub videos: u32,
    pub documents: u32,
    pub works: u32,
    pub others: u32,
    pub total_video_duration_secs: u64,
    pub tasks_scanned: bool,
}

impl CourseOutlineSummary {
    fn build(chapters: &[ChapterData], tasks_scanned: bool) -> Self {
        let mut summary = Self {
            chapters: u32::try_from(chapters.len()).unwrap_or(u32::MAX),
            tasks_scanned,
            ..Self::default()
        };

        fn walk(nodes: &[ChapterData], summary: &mut CourseOutlineSummary) {
            for node in nodes {
                if node.is_leaf {
                    summary.knowledge_points += 1;
                    summary.unfinished_count += node.unfinished_count.unwrap_or_default();
                }
                if let Some(tasks) = &node.tasks {
                    for task in tasks {
                        summary.task_count += 1;
                        match task.completed {
                            Some(true) => summary.completed_task_count += 1,
                            Some(false) => summary.incomplete_task_count += 1,
                            None => summary.unknown_task_count += 1,
                        }
                        match task.kind {
                            TaskKind::Video => {
                                summary.videos += 1;
                                summary.total_video_duration_secs +=
                                    u64::from(task.duration_secs.unwrap_or_default());
                            }
                            TaskKind::Document => summary.documents += 1,
                            TaskKind::Work => summary.works += 1,
                            _ => summary.others += 1,
                        }
                    }
                }
                walk(&node.children, summary);
            }
        }

        walk(chapters, &mut summary);
        summary
    }
}

/// 课程目录与任务点
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct CourseOutlineData {
    pub semester: CourseSemesterData,
    pub course: OutlineCourseData,
    pub summary: CourseOutlineSummary,
    pub chapters: Vec<ChapterData>,
}

impl CourseOutlineData {
    fn new(
        semester: &CourseSemester,
        course: &Course,
        chapters: &[ChapterNode],
        tasks_scanned: bool,
    ) -> Self {
        let chapter_data: Vec<ChapterData> = chapters.iter().map(ChapterData::from).collect();
        let summary = CourseOutlineSummary::build(&chapter_data, tasks_scanned);
        Self {
            semester: CourseSemesterData::from(semester),
            course: OutlineCourseData::from(course),
            summary,
            chapters: chapter_data,
        }
    }
}

pub async fn run(args: CourseArgs, dump_dir: Option<&Path>) -> Result<Output, AppError> {
    let CourseArgs {
        semester,
        progress,
        command,
    } = args;
    let mut session = Session::open(dump_dir)?;

    let output = match command {
        Some(CourseCommand::Search(search)) => {
            let mut site = mhub::site(&session.http, &mut session.cookies);
            let courses = school_course::query_courses(&mut site, &search.keyword).await?;
            let data = SchoolCoursesData {
                keyword: search.keyword,
                courses: courses.iter().map(SchoolCourseData::from).collect(),
            };
            Output::new(&data, &data)?
        }
        Some(CourseCommand::Outline(outline_args)) => {
            run_outline(&mut session, &outline_args).await?
        }
        None => {
            let list = {
                let mut site = smartcourse::site(&session.http, &mut session.cookies);
                course::fetch_study_courses(&mut site, semester.as_ref()).await?
            };
            let progress_values = if progress {
                fetch_progress_for_courses(&session, &list.courses).await
            } else {
                Vec::new()
            };
            let data = StudyCoursesData::new(&list, &progress_values);
            Output::new(&data, &data)?
        }
    };

    session.finish()?;
    Ok(output)
}

async fn run_outline(session: &mut Session, args: &CourseOutlineArgs) -> Result<Output, AppError> {
    let (semester, course, mut chapters) = {
        let mut site = smartcourse::site(&session.http, &mut session.cookies);
        let list = course::fetch_study_courses(&mut site, args.semester.as_ref()).await?;
        let course = args
            .index
            .checked_sub(1)
            .and_then(|position| list.courses.get(position as usize).cloned())
            .ok_or_else(|| {
                AppError::usage(format!(
                    "课程序号 {} 超出范围（{} 共 {} 门）",
                    args.index,
                    list.semester.name,
                    list.courses.len()
                ))
                .with_hint("运行 `hust course` 查看课程列表")
            })?;
        let chapters = outline::fetch_chapters(&mut site, &course).await?;
        (list.semester, course, chapters)
    };

    if args.tasks && !chapters.is_empty() {
        let ids = outline::leaf_ids(&chapters);
        let tasks =
            fetch_leaf_tasks_for_course(session, &course, &ids, usize::from(args.concurrency))
                .await?;
        outline::attach_tasks(&mut chapters, &tasks);
    }

    let data = CourseOutlineData::new(&semester, &course, &chapters, args.tasks);
    Output::new(&data, &data)
}

async fn fetch_progress_for_courses(
    session: &Session,
    courses: &[Course],
) -> Vec<Option<StudyProgress>> {
    const CONCURRENCY: usize = 4;
    let mut progress = vec![None; courses.len()];
    let indices: Vec<usize> = courses
        .iter()
        .enumerate()
        .filter(|(_, course)| {
            !course.course_id.trim().is_empty()
                && course.class_id.is_some()
                && course.person_id.is_some()
                && course.kc_enc.is_some()
        })
        .map(|(index, _)| index)
        .collect();
    let snapshot = session.cookies.clone();
    for chunk in indices.chunks(CONCURRENCY) {
        let mut set = JoinSet::new();
        for &index in chunk {
            let http = session.http.clone();
            let mut jar = snapshot.clone();
            let course = courses[index].clone();
            set.spawn(async move {
                let mut site = smartcourse::site_with(
                    &http,
                    &mut jar,
                    SMARTCOURSE_BASE_URL,
                    CAS_SERVICE_LOGIN_URL,
                );
                let result = course::fetch_study_progress(&mut site, &course).await;
                (index, result)
            });
        }
        while let Some(joined) = set.join_next().await {
            match joined {
                Ok((index, Ok(value))) => progress[index] = Some(value),
                Ok((_, Err(error))) => tracing::warn!(%error, "学习进度查询失败"),
                Err(error) => tracing::warn!(%error, "学习进度查询任务异常"),
            }
        }
    }
    progress
}

async fn fetch_leaf_tasks_for_course(
    session: &Session,
    course: &Course,
    leaf_ids: &[String],
    concurrency: usize,
) -> Result<HashMap<String, Vec<TaskPoint>>, AppError> {
    let concurrency = concurrency.max(1);
    let snapshot = session.cookies.clone();
    let mut tasks = HashMap::with_capacity(leaf_ids.len());
    for chunk in leaf_ids.chunks(concurrency) {
        let mut set = JoinSet::new();
        for knowledge_id in chunk {
            let http = session.http.clone();
            let mut jar = snapshot.clone();
            let course = course.clone();
            let knowledge_id = knowledge_id.clone();
            set.spawn(async move {
                let mut site = smartcourse::site_with(
                    &http,
                    &mut jar,
                    SMARTCOURSE_BASE_URL,
                    CAS_SERVICE_LOGIN_URL,
                );
                let result = outline::fetch_leaf_tasks(&mut site, &course, &knowledge_id).await;
                (knowledge_id, result)
            });
        }
        while let Some(joined) = set.join_next().await {
            let (knowledge_id, result) =
                joined.map_err(|error| AppError::other(format!("任务点抓取任务异常：{error}")))?;
            tasks.insert(knowledge_id, result?);
        }
    }
    Ok(tasks)
}

fn format_decimal(value: Option<&str>) -> String {
    value.map_or_else(|| "-".to_owned(), str::to_owned)
}

fn format_hours(value: Option<u32>) -> String {
    value.map_or_else(|| "-".to_owned(), |value| value.to_string())
}

fn format_progress(progress: Option<&StudyProgressData>) -> String {
    progress.map_or_else(
        || "-".to_owned(),
        |progress| {
            format!(
                "{}% ({}/{})",
                progress.percent, progress.finish_job_count, progress.job_count
            )
        },
    )
}

impl From<&StudyCoursesData> for Type {
    fn from(data: &StudyCoursesData) -> Self {
        if data.courses.is_empty() {
            return Hint::new(
                HintLevel::Info,
                format!("{} 未查询到我学的课。", data.semester.name),
            )
            .into();
        }

        let mut table = Table::new(
            format!(
                "我学的课 · {} · 共 {} 门",
                data.semester.name,
                data.courses.len()
            ),
            ["课程", "学分", "课时", "进度"],
        )
        .index(1);
        for course in &data.courses {
            table.push_row([
                course.name.clone(),
                format_decimal(course.credits.as_deref()),
                format_hours(course.hours),
                format_progress(course.progress.as_ref()),
            ]);
        }
        table.into()
    }
}

fn format_duration_clock(secs: Option<u32>) -> String {
    let Some(total) = secs else {
        return "-".to_owned();
    };
    let hours = total / 3600;
    let minutes = (total % 3600) / 60;
    let seconds = total % 60;
    if hours > 0 {
        format!("{hours}:{minutes:02}:{seconds:02}")
    } else {
        format!("{minutes}:{seconds:02}")
    }
}

fn format_total_hours(secs: u64) -> String {
    format!("{:.2} 小时", secs as f64 / 3600.0)
}

fn chapter_label(node: &ChapterData) -> String {
    match (&node.number, node.title.is_empty()) {
        (Some(number), false) => format!("{number} {}", node.title),
        (Some(number), true) => number.clone(),
        (None, false) => node.title.clone(),
        (None, true) => node.id.clone(),
    }
}

fn push_chapter_rows(table: &mut Table, nodes: &[ChapterData]) {
    for node in nodes {
        let number = node.number.clone().unwrap_or_else(|| node.id.clone());
        let indent = "  ".repeat(node.level.saturating_sub(1) as usize);
        let status = if node.is_leaf {
            match node.completed {
                Some(true) => "已完成".to_owned(),
                Some(false) => node
                    .unfinished_count
                    .map_or_else(|| "未完成".to_owned(), |count| format!("{count} 项待完成")),
                None => "-".to_owned(),
            }
        } else {
            "-".to_owned()
        };
        table.push_row([number, format!("{indent}{}", node.title), status]);
        push_chapter_rows(table, &node.children);
    }
}

fn push_task_rows(table: &mut Table, nodes: &[ChapterData]) {
    for node in nodes {
        if let Some(tasks) = &node.tasks {
            for task in tasks {
                let status = match task.completed {
                    Some(true) => "已完成",
                    Some(false) => "未完成",
                    None => "未知",
                };
                table.push_row([
                    chapter_label(node),
                    task.kind.to_string(),
                    task.name.clone(),
                    format_duration_clock(task.duration_secs),
                    status.to_owned(),
                ]);
            }
        }
        push_task_rows(table, &node.children);
    }
}

impl From<&CourseOutlineData> for Type {
    fn from(data: &CourseOutlineData) -> Self {
        if data.chapters.is_empty() {
            return Hint::new(
                HintLevel::Info,
                format!("课程「{}」暂无章节内容。", data.course.name),
            )
            .into();
        }

        if data.summary.tasks_scanned {
            if data.summary.task_count == 0 {
                return Hint::new(
                    HintLevel::Info,
                    format!("课程「{}」未扫描到任务点。", data.course.name),
                )
                .into();
            }
            let title = format!(
                "任务点 · {} · 共 {} 个 · 已完成 {} / 未完成 {} / 未知 {} · 视频 {} / 文档 {} / 测验 {} / 其他 {} · 视频总时长 {}",
                data.course.name,
                data.summary.task_count,
                data.summary.completed_task_count,
                data.summary.incomplete_task_count,
                data.summary.unknown_task_count,
                data.summary.videos,
                data.summary.documents,
                data.summary.works,
                data.summary.others,
                format_total_hours(data.summary.total_video_duration_secs),
            );
            let mut table = Table::new(title, ["章节", "类型", "名称", "时长", "状态"]);
            push_task_rows(&mut table, &data.chapters);
            return table.into();
        }

        let title = format!(
            "课程目录 · {} · {} 章 · {} 个知识点 · 待完成 {}",
            data.course.name,
            data.summary.chapters,
            data.summary.knowledge_points,
            data.summary.unfinished_count,
        );
        let mut table = Table::new(title, ["编号", "标题", "状态"]);
        push_chapter_rows(&mut table, &data.chapters);
        table.into()
    }
}

fn format_span(start: Option<u32>, end: Option<u32>, unit: &str) -> Option<String> {
    match (start, end) {
        (Some(start), Some(end)) if start == end => Some(format!("第{start}{unit}")),
        (Some(start), Some(end)) => Some(format!("第{start}-{end}{unit}")),
        (Some(start), None) => Some(format!("第{start}{unit}")),
        (None, Some(end)) => Some(format!("至第{end}{unit}")),
        (None, None) => None,
    }
}

fn format_schedule(schedule: &CourseScheduleData) -> String {
    let mut parts = Vec::new();
    if let Some(weekday) = schedule
        .weekday
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
    {
        parts.push(weekday.to_owned());
    }
    if let Some(periods) = format_span(schedule.start_period, schedule.end_period, "节") {
        parts.push(periods);
    }
    if let Some(weeks) = format_span(schedule.start_week, schedule.end_week, "周") {
        parts.push(weeks);
    }
    if let Some(classroom) = schedule
        .classroom
        .as_deref()
        .map(str::trim)
        .filter(|text| !text.is_empty())
    {
        parts.push(classroom.to_owned());
    }
    if parts.is_empty() {
        "-".to_owned()
    } else {
        parts.join(" ")
    }
}

fn format_schedules(schedules: &[CourseScheduleData]) -> String {
    let rendered: Vec<String> = schedules
        .iter()
        .map(format_schedule)
        .filter(|text| text != "-")
        .collect();
    if rendered.is_empty() {
        "-".to_owned()
    } else {
        rendered.join("；")
    }
}

fn format_teachers(schedules: &[CourseScheduleData]) -> String {
    let mut teachers: Vec<&str> = Vec::new();
    for schedule in schedules {
        if let Some(teacher) = schedule
            .teacher
            .as_deref()
            .map(str::trim)
            .filter(|text| !text.is_empty())
            && !teachers.contains(&teacher)
        {
            teachers.push(teacher);
        }
    }
    if teachers.is_empty() {
        "-".to_owned()
    } else {
        teachers.join("、")
    }
}

impl From<&SchoolCoursesData> for Type {
    fn from(data: &SchoolCoursesData) -> Self {
        if data.courses.is_empty() {
            return Hint::new(
                HintLevel::Info,
                format!("未查询到与 `{}` 相关的课程。", data.keyword),
            )
            .into();
        }

        let mut table = Table::new(
            format!("全校课程 · {} · 共 {} 条", data.keyword, data.courses.len()),
            ["课程", "课号", "课堂", "教师", "安排"],
        )
        .index(1);
        for course in &data.courses {
            table.push_row([
                course.name.clone(),
                format::non_empty_or_dash(Some(course.code.as_str())),
                format::non_empty_or_dash(Some(course.class_name.as_str())),
                format_teachers(&course.schedules),
                format_schedules(&course.schedules),
            ]);
        }
        table.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::output::{Render, Theme};
    use crate::providers::smartcourse::course::{Course, CourseSemester};
    use rust_decimal::Decimal;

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
            course_id: "demo-cid".to_owned(),
            class_id: Some("demo-class".to_owned()),
            person_id: Some("demo-person".to_owned()),
            kc_enc: Some("demo-kc".to_owned()),
        }
    }

    fn sample_progress() -> StudyProgress {
        StudyProgress {
            percent: 75,
            job_count: 8,
            finish_job_count: 6,
        }
    }

    fn sample_outline_chapters(with_tasks: bool) -> Vec<ChapterNode> {
        let tasks = with_tasks.then(|| {
            vec![
                TaskPoint {
                    kind: TaskKind::Video,
                    name: "1.1 示例视频.mp4".to_owned(),
                    job_id: Some("job-v1".to_owned()),
                    object_id: Some("obj-v1".to_owned()),
                    work_id: None,
                    size_bytes: Some(1024),
                    duration_secs: Some(821),
                    played_ms: Some(120500),
                    completed: Some(false),
                },
                TaskPoint {
                    kind: TaskKind::Work,
                    name: "1.1 章节测验".to_owned(),
                    job_id: Some("job-w1".to_owned()),
                    object_id: None,
                    work_id: Some("work-1".to_owned()),
                    size_bytes: None,
                    duration_secs: None,
                    played_ms: None,
                    completed: None,
                },
            ]
        });
        vec![ChapterNode {
            id: "100".to_owned(),
            title: "静力学".to_owned(),
            number: Some("1".to_owned()),
            level: 1,
            is_leaf: false,
            unfinished_count: None,
            completed: None,
            tasks: None,
            children: vec![ChapterNode {
                id: "101".to_owned(),
                title: "基本概念".to_owned(),
                number: Some("1.1".to_owned()),
                level: 2,
                is_leaf: true,
                unfinished_count: Some(2),
                completed: Some(false),
                tasks,
                children: Vec::new(),
            }],
        }]
    }

    fn sample_school_course() -> SchoolCourse {
        SchoolCourse {
            name: "C++程序设计（本）".to_owned(),
            code: "DEMO001".to_owned(),
            class_name: "示例课堂1：张三".to_owned(),
            schedules: vec![
                CourseSchedule {
                    teacher: Some("张三".to_owned()),
                    weekday: Some("星期三".to_owned()),
                    classroom: Some("示例楼A101".to_owned()),
                    start_week: Some(3),
                    end_week: Some(12),
                    start_period: Some(7),
                    end_period: Some(8),
                },
                CourseSchedule {
                    teacher: Some("张三".to_owned()),
                    weekday: Some("星期一".to_owned()),
                    classroom: Some("示例楼B201".to_owned()),
                    start_week: Some(3),
                    end_week: Some(12),
                    start_period: Some(9),
                    end_period: Some(12),
                },
            ],
        }
    }

    #[test]
    fn study_courses_json_is_semantic_and_human_contains_table() {
        let list = CourseList {
            semester: sample_semester(),
            courses: vec![
                sample_course("示例课程甲", Some(Decimal::from(3)), Some(48)),
                sample_course("示例课程乙", Some(Decimal::new(25, 1)), Some(40)),
            ],
        };
        let data = StudyCoursesData::new(&list, &[Some(sample_progress()), None]);
        let output = Output::new(&data, &data).expect("构造输出");

        assert_eq!(output.data()["semester"]["code"], "20011");
        assert_eq!(output.data()["semester"]["name"], "2001-2002第一学期");
        assert_eq!(output.data()["courses"][0]["name"], "示例课程甲");
        assert_eq!(output.data()["courses"][0]["course_id"], "demo-cid");
        assert_eq!(output.data()["courses"][0]["class_id"], "demo-class");
        assert_eq!(output.data()["courses"][0]["person_id"], "demo-person");
        assert_eq!(output.data()["courses"][0]["credits"], "3");
        assert_eq!(output.data()["courses"][0]["hours"], 48);
        assert_eq!(output.data()["courses"][0]["progress"]["percent"], 75);
        assert_eq!(output.data()["courses"][0]["progress"]["job_count"], 8);
        assert_eq!(
            output.data()["courses"][0]["progress"]["finish_job_count"],
            6
        );
        assert_eq!(output.data()["courses"][1]["credits"], "2.5");
        assert_eq!(
            output.data()["courses"][1]["progress"],
            serde_json::Value::Null
        );

        let text = output.human().human(&Theme::NoColor, 100);
        assert!(
            text.contains("我学的课 · 2001-2002第一学期 · 共 2 门"),
            "{text}"
        );
        assert!(text.contains("示例课程甲"), "{text}");
        assert!(text.contains("48"), "{text}");
        assert!(text.contains("2.5"), "{text}");
        assert!(text.contains("75% (6/8)"), "{text}");
    }

    #[test]
    fn outline_chapters_render_summary() {
        let course = sample_course("示例课程甲", Some(Decimal::from(3)), Some(48));
        let chapters = sample_outline_chapters(false);
        let data = CourseOutlineData::new(&sample_semester(), &course, &chapters, false);
        let output = Output::new(&data, &data).expect("构造输出");

        assert_eq!(output.data()["course"]["course_id"], "demo-cid");
        assert_eq!(output.data()["summary"]["chapters"], 1);
        assert_eq!(output.data()["summary"]["knowledge_points"], 1);
        assert_eq!(output.data()["summary"]["unfinished_count"], 2);
        assert_eq!(output.data()["summary"]["tasks_scanned"], false);
        assert_eq!(output.data()["chapters"][0]["children"][0]["id"], "101");
        assert_eq!(
            output.data()["chapters"][0]["children"][0]["tasks"],
            serde_json::Value::Null
        );

        let text = output.human().human(&Theme::NoColor, 120);
        assert!(
            text.contains("课程目录 · 示例课程甲 · 1 章 · 1 个知识点 · 待完成 2"),
            "{text}"
        );
        assert!(text.contains("基本概念"), "{text}");
        assert!(text.contains("2 项待完成"), "{text}");
    }

    #[test]
    fn outline_tasks_render_summary_and_rows() {
        let course = sample_course("示例课程甲", Some(Decimal::from(3)), Some(48));
        let chapters = sample_outline_chapters(true);
        let data = CourseOutlineData::new(&sample_semester(), &course, &chapters, true);
        let output = Output::new(&data, &data).expect("构造输出");

        assert_eq!(output.data()["summary"]["tasks_scanned"], true);
        assert_eq!(output.data()["summary"]["task_count"], 2);
        assert_eq!(output.data()["summary"]["completed_task_count"], 0);
        assert_eq!(output.data()["summary"]["incomplete_task_count"], 1);
        assert_eq!(output.data()["summary"]["unknown_task_count"], 1);
        assert_eq!(output.data()["summary"]["videos"], 1);
        assert_eq!(output.data()["summary"]["works"], 1);
        assert_eq!(output.data()["summary"]["total_video_duration_secs"], 821);
        assert_eq!(
            output.data()["chapters"][0]["children"][0]["tasks"][0]["kind"],
            "video"
        );
        assert_eq!(
            output.data()["chapters"][0]["children"][0]["tasks"][1]["work_id"],
            "work-1"
        );

        let text = output.human().human(&Theme::NoColor, 160);
        assert!(
            text.contains(
                "任务点 · 示例课程甲 · 共 2 个 · 已完成 0 / 未完成 1 / 未知 1 · 视频 1 / 文档 0 / 测验 1 / 其他 0"
            ),
            "{text}"
        );
        assert!(text.contains("13:41"), "{text}");
        assert!(text.contains("未完成"), "{text}");
        assert!(text.contains("未知"), "{text}");
    }

    #[test]
    fn empty_outline_shows_hint() {
        let course = sample_course("示例课程甲", Some(Decimal::from(3)), Some(48));
        let data = CourseOutlineData::new(&sample_semester(), &course, &[], false);
        let output = Output::new(&data, &data).expect("构造输出");
        assert_eq!(output.data()["chapters"], serde_json::json!([]));
        let text = output.human().human(&Theme::NoColor, 100);
        assert!(text.contains("课程「示例课程甲」暂无章节内容。"), "{text}");
    }

    #[test]
    fn empty_outline_tasks_shows_hint() {
        let course = sample_course("示例课程甲", Some(Decimal::from(3)), Some(48));
        let mut chapters = sample_outline_chapters(false);
        chapters[0].children[0].tasks = Some(Vec::new());
        let data = CourseOutlineData::new(&sample_semester(), &course, &chapters, true);
        let output = Output::new(&data, &data).expect("构造输出");
        let text = output.human().human(&Theme::NoColor, 100);
        assert!(
            text.contains("课程「示例课程甲」未扫描到任务点。"),
            "{text}"
        );
    }

    #[test]
    fn empty_study_courses_keep_array_and_show_hint() {
        let list = CourseList {
            semester: sample_semester(),
            courses: Vec::new(),
        };
        let data = StudyCoursesData::from(&list);
        let output = Output::new(&data, &data).expect("构造输出");
        assert_eq!(output.data()["courses"], serde_json::json!([]));
        let text = output.human().human(&Theme::NoColor, 100);
        assert!(
            text.contains("2001-2002第一学期 未查询到我学的课。"),
            "{text}"
        );
    }

    #[test]
    fn school_courses_json_is_semantic_and_human_contains_schedules() {
        let data = SchoolCoursesData {
            keyword: "C++".to_owned(),
            courses: vec![SchoolCourseData::from(&sample_school_course())],
        };
        let output = Output::new(&data, &data).expect("构造输出");

        assert_eq!(output.data()["keyword"], "C++");
        assert_eq!(output.data()["courses"][0]["name"], "C++程序设计（本）");
        assert_eq!(output.data()["courses"][0]["code"], "DEMO001");
        assert_eq!(
            output.data()["courses"][0]["schedules"][0]["weekday"],
            "星期三"
        );
        assert_eq!(output.data()["courses"][0]["schedules"][0]["start_week"], 3);

        let text = output.human().human(&Theme::NoColor, 300);
        assert!(text.contains("全校课程 · C++ · 共 1 条"), "{text}");
        assert!(text.contains("C++程序设计（本）"), "{text}");
        assert!(text.contains("DEMO001"), "{text}");
        assert!(text.contains("示例课堂1：张三"), "{text}");
        assert!(
            text.contains("星期三 第7-8节 第3-12周 示例楼A101"),
            "{text}"
        );
        assert!(
            text.contains("星期一 第9-12节 第3-12周 示例楼B201"),
            "{text}"
        );
    }

    #[test]
    fn empty_school_courses_keep_array_and_show_hint() {
        let data = SchoolCoursesData {
            keyword: "不存在".to_owned(),
            courses: Vec::new(),
        };
        let output = Output::new(&data, &data).expect("构造输出");
        assert_eq!(output.data()["courses"], serde_json::json!([]));
        let text = output.human().human(&Theme::NoColor, 100);
        assert!(text.contains("未查询到与 `不存在` 相关的课程。"), "{text}");
    }

    #[test]
    fn formats_schedule_edges() {
        let schedule = CourseScheduleData {
            teacher: None,
            weekday: None,
            classroom: None,
            start_week: Some(4),
            end_week: Some(4),
            start_period: Some(2),
            end_period: None,
        };
        assert_eq!(format_schedule(&schedule), "第2节 第4周");

        let empty = CourseScheduleData {
            teacher: None,
            weekday: None,
            classroom: None,
            start_week: None,
            end_week: Some(5),
            start_period: None,
            end_period: None,
        };
        assert_eq!(format_schedule(&empty), "至第5周");
        assert_eq!(format_schedules(&[]), "-");
    }
}
