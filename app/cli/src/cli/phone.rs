//! phone 子命令参数

use clap::Args;

#[derive(Debug, Args)]
pub struct PhoneArgs {
    /// 单位名称或电话号码关键字，缺省返回全部电话
    #[arg(long, value_name = "KEYWORD")]
    pub keyword: Option<String>,
}

impl PhoneArgs {
    pub fn id(&self) -> &'static str {
        "phone"
    }
}
