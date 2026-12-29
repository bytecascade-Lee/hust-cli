//! free-room 子命令参数

use clap::{Args, Subcommand};
use jiff::civil::Date;

#[derive(Debug, Args)]
#[command(args_conflicts_with_subcommands = true)]
pub struct FreeRoomArgs {
    /// 楼栋编号（查询空闲教室时必填，可通过 `free-room buildings` 查询）
    #[arg(long, value_name = "CODE")]
    pub building: Option<String>,

    /// 查询日期（YYYY-MM-DD，缺省今天）
    #[arg(long, value_name = "DATE")]
    pub date: Option<Date>,

    /// 起始节次（1~11，缺省 1）
    #[arg(long, value_name = "PERIOD", value_parser = clap::value_parser!(u8).range(1..=11))]
    pub start: Option<u8>,

    /// 结束节次（2~12，缺省 12）
    #[arg(long, value_name = "PERIOD", value_parser = clap::value_parser!(u8).range(2..=12))]
    pub end: Option<u8>,

    #[command(subcommand)]
    pub command: Option<FreeRoomCommand>,
}

#[derive(Debug, Subcommand)]
pub enum FreeRoomCommand {
    /// 列出可查询的楼栋
    Buildings,
}

impl FreeRoomArgs {
    pub fn id(&self) -> &'static str {
        match &self.command {
            None => "free-room",
            Some(FreeRoomCommand::Buildings) => "free-room.buildings",
        }
    }
}
