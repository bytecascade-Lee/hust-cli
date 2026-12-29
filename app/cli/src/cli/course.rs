//! course 子命令参数

use clap::{Args, Subcommand};

use crate::common::semester::SemesterCode;

#[derive(Debug, Args)]
#[command(args_conflicts_with_subcommands = true)]
pub struct CourseArgs {
    /// 学期代码（例如 20011），缺省使用当前学期
    #[arg(long, value_name = "SEMESTER")]
    pub semester: Option<SemesterCode>,

    #[command(subcommand)]
    pub command: Option<CourseCommand>,
}

#[derive(Debug, Subcommand)]
pub enum CourseCommand {
    /// 按课程名称关键字查询全校课程
    Search(SchoolCourseSearchArgs),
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
        }
    }
}
