//! exam 子命令参数

use clap::{Args, Subcommand};

use crate::common::semester::SemesterCode;
use crate::providers::mhub::exam::ExamType;

#[derive(Debug, Args)]
#[command(args_conflicts_with_subcommands = true)]
pub struct ExamArgs {
    /// 学期代码，缺省使用当前学期
    #[arg(long, value_name = "SEMESTER")]
    pub semester: Option<SemesterCode>,

    /// 按课程名称过滤
    #[arg(long, value_name = "NAME")]
    pub course: Option<String>,

    /// 考试类型
    #[arg(long = "type", value_enum, default_value_t = ExamType::Normal)]
    pub exam_type: ExamType,

    #[command(subcommand)]
    pub command: Option<ExamCommand>,
}

#[derive(Debug, Subcommand)]
pub enum ExamCommand {
    /// 列出可用学期
    #[command(alias = "list")]
    Semesters,
}

impl ExamArgs {
    pub fn id(&self) -> &'static str {
        match self.command {
            Some(ExamCommand::Semesters) => "exam.semesters",
            None => "exam",
        }
    }
}
