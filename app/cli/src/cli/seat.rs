//! seat 子命令参数

use clap::{Args, Subcommand};

#[derive(Debug, Args)]
#[command(args_conflicts_with_subcommands = true)]
pub struct SeatArgs {
    /// 校区名称（缺省主校区；主校区不存在时使用第一个校区，可通过 `hust seat campuses` 查询）
    #[arg(long, value_name = "CAMPUS", conflicts_with = "building")]
    pub campus: Option<String>,

    /// 教学楼名称（运行 `hust seat` 查看可查询楼栋）
    #[arg(long, value_name = "BUILDING")]
    pub building: Option<String>,

    #[command(subcommand)]
    pub command: Option<SeatCommand>,
}

#[derive(Debug, Subcommand)]
pub enum SeatCommand {
    /// 列出可查询的校区
    Campuses,
}

impl SeatArgs {
    pub fn id(&self) -> &'static str {
        match self.command {
            Some(SeatCommand::Campuses) => "seat.campuses",
            None => "seat",
        }
    }
}
