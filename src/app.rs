//! 应用层：把 CLI 命令分发到具体处理函数

pub mod auth;
pub mod balance;
pub mod exam;
pub mod grade;
pub mod info;
pub mod schedule;

use crate::auth::store::file::FileStore;
use crate::cli::auth::AuthCommand;
use crate::cli::{CLI, Command};
use crate::config::app_paths;
use crate::error::AppError;
use crate::output::Type;

/// 打开配置文件同目录下的文件凭据存储
pub(crate) fn open_store() -> FileStore {
    FileStore::new(app_paths::config_dir())
}

pub async fn run(cli: CLI) -> Result<Type, AppError> {
    match cli.command {
        Command::Auth(args) => match args.command {
            AuthCommand::Login(args) => auth::login(args).await,
            AuthCommand::Qr(args) => auth::qr(args).await,
            AuthCommand::Status => auth::status().await,
            AuthCommand::Logout => auth::logout().await,
        },
        Command::Balance(args) => balance::run(args).await,
        Command::Exam(args) => exam::run(args).await,
        Command::Schedule(args) => schedule::run(args).await,
        Command::Grade(args) => grade::run(args).await,
        Command::Info => Ok(info::run()),
    }
}
