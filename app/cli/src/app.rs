//! 应用层：把 CLI 命令分发到具体处理函数

pub mod auth;
pub mod balance;
pub mod bill;
pub mod course;
pub mod exam;
mod format;
pub mod free_room;
pub mod grade;
pub mod homework;
pub mod info;
pub mod library;
pub mod lost;
pub mod phone;
pub mod register;
pub mod schedule;
pub mod seat;
pub mod session;
pub mod sport;
pub mod volunteer;

use crate::auth::store::file::FileStore;
use crate::cli::auth::AuthCommand;
use crate::cli::{CLI, Command};
use crate::config::app_paths;
use crate::error::AppError;
use crate::interact::terminal::TerminalPrompt;
use crate::output::Output;

/// 打开配置文件同目录下的文件凭据存储
pub(crate) fn open_store() -> FileStore {
    FileStore::new(app_paths::config_dir())
}

pub async fn run(cli: CLI) -> Result<Output, AppError> {
    let dump_dir = cli.dump_dir;
    let dump = dump_dir.as_deref();
    let json = cli.json;
    let mut prompt = TerminalPrompt::new(!json && crate::console::caps().interactive());
    match cli.command {
        Command::Auth(args) => match args.command {
            AuthCommand::Login(args) => auth::login(args, dump, json).await,
            AuthCommand::Qr(args) => auth::qr(args, dump, json).await,
            AuthCommand::Status => auth::status(dump).await,
            AuthCommand::Logout => auth::logout().await,
        }
        .map(Output::from),
        Command::Balance(args) => balance::run(args, dump, &mut prompt).await,
        Command::Bill(args) => bill::run(args, dump).await.map(Output::from),
        Command::Exam(args) => exam::run(args, dump).await.map(Output::from),
        Command::FreeRoom(args) => free_room::run(args, dump).await.map(Output::from),
        Command::Schedule(args) => schedule::run(args, dump).await.map(Output::from),
        Command::Grade(args) => grade::run(args, dump).await.map(Output::from),
        Command::Homework(args) => homework::run(args, dump).await.map(Output::from),
        Command::Course(args) => course::run(args, dump).await.map(Output::from),
        Command::Seat(args) => seat::run(args, dump).await.map(Output::from),
        Command::Sport(args) => sport::run(args, dump).await.map(Output::from),
        Command::Phone(args) => phone::run(args, dump).await.map(Output::from),
        Command::Register(args) => register::run(args, dump).await.map(Output::from),
        Command::Library(args) => library::run(args, dump).await.map(Output::from),
        Command::Lost(args) => lost::run(args, dump).await.map(Output::from),
        Command::Volunteer(args) => volunteer::run(args, dump).await.map(Output::from),
        Command::Info => info::run(),
    }
}
