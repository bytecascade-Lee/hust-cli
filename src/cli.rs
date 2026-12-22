//! 命令行参数定义

pub mod auth;
pub mod balance;
pub mod exam;
pub mod grade;
pub mod schedule;

use auth::AuthArgs;
use balance::BalanceArgs;
use clap::{ArgAction, Parser, Subcommand};
use exam::ExamArgs;
use grade::GradeArgs;
use schedule::ScheduleArgs;

#[derive(Debug, Parser)]
#[command(name = "hust", version, about = "HUST 校园服务命令行工具")]
pub struct CLI {
    /// 输出机器可读的 JSON（暂未实现）
    #[arg(long, global = true)]
    pub json: bool,

    /// 提高日志详细程度：-v 调试，-vv 追踪，-vvv 同时输出到终端
    #[arg(short = 'v', long = "verbose", action = ArgAction::Count, global = true)]
    pub verbose: u8,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// 身份验证和会话管理
    Auth(AuthArgs),
    /// 查询校园卡与网费余额
    Balance(BalanceArgs),
    /// 查询考试安排
    Exam(ExamArgs),
    /// 查询课程表
    Schedule(ScheduleArgs),
    /// 查询成绩
    Grade(GradeArgs),
    /// 显示版本与构建信息
    Info,
}
