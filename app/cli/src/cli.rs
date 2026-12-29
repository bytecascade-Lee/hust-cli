//! 命令行参数定义

pub mod auth;
pub mod balance;
pub mod bill;
pub mod course;
pub mod exam;
pub mod free_room;
pub mod grade;
pub mod homework;
pub mod library;
pub mod lost;
pub mod phone;
pub mod register;
pub mod schedule;
pub mod seat;
pub mod sport;
pub mod volunteer;

use std::path::PathBuf;

use auth::AuthArgs;
use balance::BalanceArgs;
use bill::BillArgs;
use clap::{ArgAction, Parser, Subcommand};
use course::CourseArgs;
use exam::ExamArgs;
use free_room::FreeRoomArgs;
use grade::GradeArgs;
use homework::HomeworkArgs;
use library::LibraryArgs;
use lost::LostArgs;
use phone::PhoneArgs;
use register::RegisterArgs;
use schedule::ScheduleArgs;
use seat::SeatArgs;
use sport::SportArgs;
use volunteer::VolunteerArgs;

/// 顶层帮助界面的品牌标识，编译时嵌入二进制
const LOGO: &str = include_str!("../../../resources/cli/logo.txt");

#[derive(Debug, Parser)]
#[command(
    name = "hust",
    version,
    about = "HUST 校园服务命令行工具",
    before_help = LOGO
)]
pub struct CLI {
    /// 输出机器可读的 JSON
    #[arg(long, global = true)]
    pub json: bool,

    /// 禁用彩色输出
    #[arg(long, global = true)]
    pub no_color: bool,

    /// 提高日志详细程度：-v 调试，-vv 追踪，-vvv 同时输出到终端
    #[arg(short = 'v', long = "verbose", action = ArgAction::Count, global = true)]
    pub verbose: u8,

    /// 把原始 HTTP 响应落盘到指定目录，便于采集协议夹具
    #[arg(long, global = true, value_name = "DIR", env = "HUST_CLI_DUMP_DIR")]
    pub dump_dir: Option<PathBuf>,

    #[command(subcommand)]
    pub command: Command,
}

#[derive(Debug, Subcommand)]
pub enum Command {
    /// 身份验证和会话管理
    Auth(AuthArgs),
    /// 查询校园卡与网费余额
    Balance(BalanceArgs),
    /// 查询校园卡消费与充值账单
    #[command(alias = "bills")]
    Bill(BillArgs),
    /// 查询考试安排
    Exam(ExamArgs),
    /// 查询空闲教室
    FreeRoom(FreeRoomArgs),
    /// 查询课程表
    Schedule(ScheduleArgs),
    /// 查询成绩
    Grade(GradeArgs),
    /// 查询智慧课程平台作业列表
    #[command(alias = "work")]
    Homework(HomeworkArgs),
    /// 查询智慧课程平台我学的课
    #[command(alias = "courses")]
    Course(CourseArgs),
    /// 查询自习座位占用情况
    #[command(alias = "seats")]
    Seat(SeatArgs),
    /// 查询学校体育体测成绩
    #[command(alias = "pft")]
    Sport(SportArgs),
    /// 查询全校电话
    Phone(PhoneArgs),
    /// 查询学期注册信息
    Register(RegisterArgs),
    /// 查询图书馆当前借阅与历史借阅
    #[command(alias = "lib")]
    Library(LibraryArgs),
    /// 查询失物招领信息
    Lost(LostArgs),
    /// 查询第二课堂成绩单与志愿时长
    Volunteer(VolunteerArgs),
    /// 显示版本与构建信息
    Info,
}

impl Command {
    /// 稳定的命令标识，用于 JSON 信封
    pub fn id(&self) -> &'static str {
        match self {
            Command::Auth(args) => args.command.id(),
            Command::Balance(args) => args.id(),
            Command::Bill(args) => args.id(),
            Command::Exam(args) => args.id(),
            Command::FreeRoom(args) => args.id(),
            Command::Schedule(args) => args.id(),
            Command::Grade(args) => args.id(),
            Command::Homework(args) => args.id(),
            Command::Course(args) => args.id(),
            Command::Seat(args) => args.id(),
            Command::Sport(args) => args.id(),
            Command::Phone(args) => args.id(),
            Command::Register(args) => args.id(),
            Command::Library(args) => args.id(),
            Command::Lost(args) => args.id(),
            Command::Volunteer(args) => args.id(),
            Command::Info => "info",
        }
    }

    /// 结果来源：网络请求为 `live`，本地结果为 `local`
    pub fn source(&self) -> &'static str {
        match self {
            Command::Auth(args) => args.command.source(),
            Command::Balance(_)
            | Command::Bill(_)
            | Command::Exam(_)
            | Command::FreeRoom(_)
            | Command::Schedule(_)
            | Command::Grade(_)
            | Command::Homework(_)
            | Command::Course(_)
            | Command::Seat(_)
            | Command::Sport(_)
            | Command::Phone(_)
            | Command::Register(_)
            | Command::Library(_)
            | Command::Lost(_)
            | Command::Volunteer(_) => "live",
            Command::Info => "local",
        }
    }
}
