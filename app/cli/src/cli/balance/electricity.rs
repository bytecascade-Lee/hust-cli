//! balance electricity 子命令参数

use clap::{Args, Subcommand};

#[derive(Debug, Args)]
pub struct ElectricityArgs {
    #[command(subcommand)]
    pub command: Option<ElectricityCommand>,
}

#[derive(Debug, Subcommand)]
pub enum ElectricityCommand {
    /// 配置电费房间（缺少参数时在 TTY 中交互补全；非 TTY 或 --json 返回交互不可用错误）
    Config(ElectricityConfigArgs),
    /// 列出可选区域、楼栋、楼层或房间
    List(ElectricityListArgs),
}

impl ElectricityArgs {
    pub fn id(&self) -> &'static str {
        match &self.command {
            None => "balance.electricity",
            Some(ElectricityCommand::Config(_)) => "balance.electricity.config",
            Some(ElectricityCommand::List(_)) => "balance.electricity.list",
        }
    }
}

#[derive(Debug, Args)]
pub struct ElectricityConfigArgs {
    /// 区域 ID；不填则在终端中交互选择
    #[arg(long, value_name = "ID")]
    pub area: Option<String>,

    /// 楼栋 ID；不填则在终端中交互选择
    #[arg(long, value_name = "ID")]
    pub building: Option<String>,

    /// 楼层；不填则在终端中交互选择
    #[arg(long, value_name = "N", value_parser = clap::value_parser!(u32).range(1..))]
    pub floor: Option<u32>,

    /// 房间 ID；不填则在终端中交互选择
    #[arg(long, value_name = "ID")]
    pub room: Option<String>,
}

#[derive(Debug, Args)]
pub struct ElectricityListArgs {
    /// 区域 ID；不填则列出所有区域
    #[arg(long, value_name = "ID")]
    pub area: Option<String>,

    /// 楼栋 ID；必须同时提供 --area
    #[arg(long, value_name = "ID", requires = "area")]
    pub building: Option<String>,

    /// 楼层；填写后列出该层房间，必须同时提供 --area 和 --building
    #[arg(
        long,
        value_name = "N",
        requires_all = ["area", "building"],
        value_parser = clap::value_parser!(u32).range(1..)
    )]
    pub floor: Option<u32>,
}
