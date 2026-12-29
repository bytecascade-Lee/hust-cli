//! homework 子命令参数

use clap::Args;

#[derive(Debug, Args)]
pub struct HomeworkArgs {
    /// 只查询指定页；缺省查询全部页
    #[arg(long, value_name = "PAGE", value_parser = clap::value_parser!(u32).range(1..))]
    pub page: Option<u32>,
}

impl HomeworkArgs {
    pub fn id(&self) -> &'static str {
        "homework"
    }
}
