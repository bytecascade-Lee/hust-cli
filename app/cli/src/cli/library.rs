//! library 子命令参数

use clap::{Args, Subcommand};

#[derive(Debug, Args)]
pub struct LibraryArgs {
    #[command(subcommand)]
    pub command: Option<LibraryCommand>,
}

#[derive(Debug, Subcommand)]
pub enum LibraryCommand {
    /// 查询当前借阅
    Current,
    /// 查询历史借阅
    History(HistoryArgs),
}

#[derive(Debug, Args)]
pub struct HistoryArgs {
    /// 页码，从 1 开始
    #[arg(
        long,
        value_name = "PAGE",
        default_value_t = 1,
        value_parser = clap::value_parser!(u32).range(1..)
    )]
    pub page: u32,
}

impl LibraryArgs {
    pub fn id(&self) -> &'static str {
        match self.command {
            Some(LibraryCommand::Current) => "library.current",
            Some(LibraryCommand::History(_)) => "library.history",
            None => "library",
        }
    }
}
