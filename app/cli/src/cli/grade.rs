//! grade 子命令参数

use clap::{Args, Subcommand};

use crate::providers::mhub::grade::SemesterTerm;

#[derive(Debug, Args)]
pub struct GradeArgs {
    #[command(subcommand)]
    pub command: GradeCommand,
}

#[derive(Debug, Subcommand)]
pub enum GradeCommand {
    /// 查询单学期成绩
    Semester(SemesterGradeArgs),
    /// 查询整个学年成绩
    Year(YearGradeArgs),
    /// 查询全部成绩
    All(AllGradesArgs),
}

#[derive(Debug, Args)]
pub struct SemesterGradeArgs {
    /// 学年起始年份（例如 2001，范围 1900~2100），缺省为当前学年
    #[arg(
        long,
        value_name = "YEAR",
        value_parser = clap::value_parser!(u16).range(1900..=2100)
    )]
    pub year: Option<u16>,

    /// 学期（1 或 2），缺省为当前学期
    #[arg(long, value_enum)]
    pub semester: Option<SemesterTerm>,
}

#[derive(Debug, Args)]
pub struct YearGradeArgs {
    /// 学年起始年份（例如 2001，范围 1900~2100），缺省为当前学年
    #[arg(
        long,
        value_name = "YEAR",
        value_parser = clap::value_parser!(u16).range(1900..=2100)
    )]
    pub year: Option<u16>,
}

#[derive(Debug, Args)]
pub struct AllGradesArgs {
    /// 逐学期查询课程明细，以精确计算总绩点
    #[arg(long)]
    pub gpa: bool,
}

impl GradeArgs {
    pub fn id(&self) -> &'static str {
        match &self.command {
            GradeCommand::Semester(_) => "grade.semester",
            GradeCommand::Year(_) => "grade.year",
            GradeCommand::All(_) => "grade.all",
        }
    }
}
