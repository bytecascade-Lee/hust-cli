//! course 子命令参数

use clap::{Args, Subcommand};

use crate::common::semester::SemesterCode;

#[derive(Debug, Args)]
#[command(args_conflicts_with_subcommands = true)]
pub struct CourseArgs {
    /// 学期代码（例如 20011），缺省使用当前学期
    #[arg(long, value_name = "SEMESTER")]
    pub semester: Option<SemesterCode>,

    /// 同时查询每门课程的学习进度（每门课额外请求一次）
    #[arg(long)]
    pub progress: bool,

    #[command(subcommand)]
    pub command: Option<CourseCommand>,
}

#[derive(Debug, Subcommand)]
pub enum CourseCommand {
    /// 按课程名称关键字查询全校课程
    Search(SchoolCourseSearchArgs),
    /// 查询课程章节目录与任务点
    Outline(CourseOutlineArgs),
}

#[derive(Debug, Args)]
pub struct CourseOutlineArgs {
    /// 课程序号（`hust course` 列表中的序号，从 1 开始）
    #[arg(value_name = "INDEX", value_parser = clap::value_parser!(u32).range(1..))]
    pub index: u32,

    /// 学期代码（例如 20011），缺省使用当前学期
    #[arg(long, value_name = "SEMESTER")]
    pub semester: Option<SemesterCode>,

    /// 抓取章节目录下所有任务点（视频、文档、测验等）；请求量较大，默认不启用
    #[arg(long)]
    pub tasks: bool,

    /// 抓取任务点时的并发数（需与 --tasks 一起使用）
    #[arg(
        long,
        value_name = "N",
        default_value_t = 4,
        value_parser = clap::value_parser!(u8).range(1..=16),
        requires = "tasks"
    )]
    pub concurrency: u8,
}

#[derive(Debug, Args)]
pub struct SchoolCourseSearchArgs {
    /// 课程名称关键字（例如 C++）
    #[arg(value_name = "KEYWORD", value_parser = parse_keyword)]
    pub keyword: String,
}

fn parse_keyword(value: &str) -> Result<String, String> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        Err("查询关键字不能为空".to_owned())
    } else {
        Ok(trimmed.to_owned())
    }
}

impl CourseArgs {
    pub fn id(&self) -> &'static str {
        match &self.command {
            None => "course",
            Some(CourseCommand::Search(_)) => "course.search",
            Some(CourseCommand::Outline(_)) => "course.outline",
        }
    }
}
