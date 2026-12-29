//! balance 子命令参数

pub mod electricity;

use clap::{Args, Subcommand};

use electricity::ElectricityArgs;

#[derive(Debug, Args)]
pub struct BalanceArgs {
    #[command(subcommand)]
    pub command: Option<BalanceCommand>,
}

#[derive(Debug, Subcommand)]
pub enum BalanceCommand {
    /// 仅查询校园卡余额
    Card,
    /// 仅查询网费余额
    Net,
    /// 查询电费或管理电费房间配置
    Electricity(ElectricityArgs),
}

impl BalanceArgs {
    pub fn id(&self) -> &'static str {
        match &self.command {
            None => "balance",
            Some(BalanceCommand::Card) => "balance.card",
            Some(BalanceCommand::Net) => "balance.net",
            Some(BalanceCommand::Electricity(args)) => args.id(),
        }
    }
}
