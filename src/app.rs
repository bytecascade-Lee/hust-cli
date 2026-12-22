//! 应用层：把 CLI 命令分发到具体处理函数

pub mod auth;
pub mod balance;
pub mod exam;
pub mod grade;
pub mod info;
pub mod schedule;

use crate::auth::store::{self, CredentialStore};
use crate::cli::auth::AuthCommand;
use crate::cli::{CLI, Command};
use crate::config::Config;
use crate::error::AppError;

/// 按配置打开凭据存储，系统凭据库回退时输出警告
pub(crate) fn open_store(config: &Config) -> Result<Box<dyn CredentialStore>, AppError> {
    let opened = store::open(config.credential_store, &config.config_dir)?;
    if let Some(warning) = &opened.warning {
        eprintln!("警告：{warning}");
    }
    Ok(opened.store)
}

pub async fn run(cli: CLI) -> Result<String, AppError> {
    let store_kind = cli.credential_store;
    match cli.command {
        Command::Auth(args) => match args.command {
            AuthCommand::Login(args) => auth::login(store_kind, args).await,
            AuthCommand::Qr(args) => auth::qr(store_kind, args).await,
            AuthCommand::Status => auth::status(store_kind).await,
            AuthCommand::Logout => auth::logout(store_kind).await,
        },
        Command::Balance(args) => balance::run(store_kind, args).await,
        Command::Exam(args) => exam::run(store_kind, args).await,
        Command::Schedule(args) => schedule::run(store_kind, args).await,
        Command::Grade(args) => grade::run(store_kind, args).await,
        Command::Info => Ok(info::run()),
    }
}
