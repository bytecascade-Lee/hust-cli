//! Homepage 子命令参数

use clap::{Args, ValueEnum};

/// 项目主页所在仓库
#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Default)]
pub enum Repo {
    /// GitHub 仓库
    #[default]
    #[value(name = "github")]
    Github,
    /// CNB 仓库
    #[value(name = "cnb")]
    Cnb,
}

impl Repo {
    pub fn name(self) -> &'static str {
        match self {
            Self::Github => "github",
            Self::Cnb => "cnb",
        }
    }

    pub fn url(self) -> &'static str {
        match self {
            Self::Github => "https://github.com/bytecascade-Lee/hust-cli",
            Self::Cnb => "https://cnb.cool/ordinary-glory/hust-cli",
        }
    }
}

#[derive(Debug, Args)]
pub struct HomepageArgs {
    /// 指定仓库
    #[arg(long, value_enum, default_value = "github", value_name = "REPO")]
    pub repo: Repo,
}
