//! sport 子命令参数

use clap::{Args, Subcommand};

use crate::providers::petyxy::SemesterId;

#[derive(Debug, Args)]
#[command(args_conflicts_with_subcommands = true)]
pub struct SportArgs {
    /// 体测学期编号（可通过 `sport semesters` 查询），缺省使用当前学期
    #[arg(long, value_name = "SEMESTER")]
    pub semester: Option<SemesterId>,

    #[command(subcommand)]
    pub command: Option<SportCommand>,
}

#[derive(Debug, Subcommand)]
pub enum SportCommand {
    /// 列出可选体测学期
    #[command(alias = "periods")]
    Semesters,
}

impl SportArgs {
    pub fn id(&self) -> &'static str {
        match self.command {
            Some(SportCommand::Semesters) => "sport.semesters",
            None => "sport",
        }
    }
}
