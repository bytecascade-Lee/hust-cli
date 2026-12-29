//! lost 子命令参数

use clap::{Args, Subcommand, ValueEnum};

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Default)]
pub enum LostStatusArg {
    /// 寻找中 / 招领中
    #[default]
    Active,
    /// 已找到 / 已领走
    Closed,
}

#[derive(Debug, Args)]
pub struct LostArgs {
    /// 物品名称或描述关键字（对 mine 同样生效）
    #[arg(long, global = true, value_name = "KEYWORD")]
    pub keyword: Option<String>,

    /// 页码，从 1 开始（对 mine 同样生效）
    #[arg(
        long,
        global = true,
        value_name = "PAGE",
        default_value_t = 1,
        value_parser = clap::value_parser!(u32).range(1..)
    )]
    pub page: u32,

    /// 每页条数（对 mine 同样生效）
    #[arg(
        long,
        global = true,
        value_name = "SIZE",
        default_value_t = 12,
        value_parser = clap::value_parser!(u32).range(1..=100)
    )]
    pub size: u32,

    /// 查询状态，仅丢失/招领查询生效；缺省为寻找中/招领中
    #[arg(long, global = true, value_enum)]
    pub status: Option<LostStatusArg>,

    #[command(subcommand)]
    pub command: Option<LostCommand>,
}

#[derive(Debug, Subcommand)]
pub enum LostCommand {
    /// 查询丢失启事（默认）
    Missing,
    /// 查询招领启事
    Found,
    /// 查询我发布的失物招领
    Mine,
}

impl LostArgs {
    pub fn id(&self) -> &'static str {
        match self.command {
            Some(LostCommand::Missing) => "lost.missing",
            Some(LostCommand::Found) => "lost.found",
            Some(LostCommand::Mine) => "lost.mine",
            None => "lost",
        }
    }
}
