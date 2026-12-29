//! register 子命令参数

use clap::Args;

#[derive(Debug, Args)]
pub struct RegisterArgs {}

impl RegisterArgs {
    pub fn id(&self) -> &'static str {
        "register"
    }
}
