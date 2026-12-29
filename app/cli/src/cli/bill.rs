//! bill 子命令参数

use clap::Args;

#[derive(Debug, Args)]
pub struct BillArgs {
    /// 页码，从 1 开始
    #[arg(
        long,
        value_name = "PAGE",
        default_value_t = 1,
        value_parser = clap::value_parser!(u32).range(1..)
    )]
    pub page: u32,

    /// 每页条数，最多 1000
    #[arg(
        long,
        value_name = "SIZE",
        default_value_t = 20,
        value_parser = clap::value_parser!(u32).range(1..=1000)
    )]
    pub size: u32,

    /// 显示更多字段（支付方式、消费方式、地点、备注、订单号）
    #[arg(long)]
    pub full: bool,
}

impl BillArgs {
    pub fn id(&self) -> &'static str {
        "bill"
    }
}
