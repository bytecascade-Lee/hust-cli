//! course 子命令参数

use clap::Args;

use crate::common::semester::SemesterCode;

#[derive(Debug, Args)]
pub struct CourseArgs {
    /// 学期代码（例如 20261），缺省使用当前学期
    #[arg(long, value_name = "CODE")]
    pub semester: Option<SemesterCode>,
}

impl CourseArgs {
    pub fn id(&self) -> &'static str {
        "course"
    }
}
