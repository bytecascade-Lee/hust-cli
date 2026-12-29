//! schedule 子命令参数

use clap::{Args, Subcommand};
use jiff::civil::Date;

use crate::common::semester::SemesterCode;

#[derive(Debug, Args)]
pub struct ScheduleArgs {
    #[command(subcommand)]
    pub command: Option<ScheduleCommand>,
}

#[derive(Debug, Subcommand)]
pub enum ScheduleCommand {
    /// 查询指定日期的课表（不指定子命令时的默认行为）
    Today(TodayArgs),
    /// 查询按周课表
    Week(WeekArgs),
    /// 查询整学期课表
    Semester(SemesterArgs),
}

#[derive(Debug, Args)]
pub struct TodayArgs {
    /// 查询日期（YYYY-MM-DD，缺省今天）
    #[arg(long, value_name = "DATE")]
    pub date: Option<Date>,
}

#[derive(Debug, Args)]
pub struct WeekArgs {
    /// 学期代码，缺省使用当前学期
    #[arg(long, value_name = "SEMESTER")]
    pub semester: Option<SemesterCode>,

    /// 周次（缺省当前周）
    #[arg(long, value_name = "WEEK", value_parser = clap::value_parser!(u32).range(1..))]
    pub week: Option<u32>,
}

#[derive(Debug, Args)]
pub struct SemesterArgs {
    /// 学期代码，缺省使用当前学期
    #[arg(long, value_name = "SEMESTER")]
    pub semester: Option<SemesterCode>,
}

impl ScheduleArgs {
    pub fn id(&self) -> &'static str {
        match &self.command {
            None => "schedule",
            Some(ScheduleCommand::Today(_)) => "schedule.today",
            Some(ScheduleCommand::Week(_)) => "schedule.week",
            Some(ScheduleCommand::Semester(_)) => "schedule.semester",
        }
    }
}
