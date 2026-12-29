//! auth 子命令参数

use std::path::PathBuf;

use clap::{Args, Subcommand};
use uuid::Uuid;

pub use crate::util::qr::QrFormat;

#[derive(Debug, Args)]
pub struct AuthArgs {
    #[command(subcommand)]
    pub command: AuthCommand,
}

#[derive(Debug, Subcommand)]
pub enum AuthCommand {
    /// 扫描二维码登录 HUSTPass CAS
    Login(LoginArgs),
    /// 两步二维码登录：创建二维码图像或等待现有 UUID
    Qr(QrArgs),
    /// 检查已保存的 CAS 会话
    Status,
    /// 删除已保存的 CAS 会话
    Logout,
}

impl AuthCommand {
    pub fn id(&self) -> &'static str {
        match self {
            AuthCommand::Login(_) => "auth.login",
            AuthCommand::Qr(_) => "auth.qr",
            AuthCommand::Status => "auth.status",
            AuthCommand::Logout => "auth.logout",
        }
    }

    pub fn source(&self) -> &'static str {
        match self {
            AuthCommand::Logout => "local",
            AuthCommand::Qr(args) if args.uuid.is_none() => "local",
            _ => "live",
        }
    }
}

#[derive(Debug, Args)]
pub struct LoginArgs {
    /// 二维码渲染格式
    #[arg(long, value_enum, default_value_t = QrFormat::Auto)]
    pub qr_format: QrFormat,
}

#[derive(Debug, Args)]
pub struct QrArgs {
    /// 步骤 1：创建二维码图片并退出
    #[arg(long)]
    pub save: bool,

    /// 将二维码图片写入指定文件（等价于同时启用 --save）
    #[arg(long, value_name = "FILE")]
    pub out: Option<PathBuf>,

    /// 步骤 2：等待扫描现有二维码 UUID
    #[arg(long, value_name = "UUID", conflicts_with_all = ["save", "out"])]
    pub uuid: Option<Uuid>,
}
