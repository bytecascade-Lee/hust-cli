//! transcript 子命令参数

use clap::Args;

#[derive(Debug, Args)]
pub struct TranscriptArgs {}

impl TranscriptArgs {
    pub fn id(&self) -> &'static str {
        "transcript"
    }
}
