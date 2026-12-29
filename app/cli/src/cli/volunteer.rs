//! volunteer 子命令参数

use clap::{Args, Subcommand};

#[derive(Debug, Args)]
pub struct VolunteerArgs {
    #[command(subcommand)]
    pub command: VolunteerCommand,
}

#[derive(Debug, Subcommand)]
pub enum VolunteerCommand {
    /// 查询第二课堂成绩单
    Grade,
}

impl VolunteerArgs {
    pub fn id(&self) -> &'static str {
        match &self.command {
            VolunteerCommand::Grade => "volunteer.grade",
        }
    }
}
