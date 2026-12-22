use std::process::ExitCode;

use clap::Parser;
use hust_cli_rs::cli::CLI;
use hust_cli_rs::{app, logger, output};

#[tokio::main]
async fn main() -> ExitCode {
    let cli = CLI::parse();
    logger::init(cli.verbose);

    match app::run(cli).await {
        Ok(text) => {
            tracing::info!("命令执行成功");
            output::success(&text);
            ExitCode::SUCCESS
        }
        Err(err) => {
            tracing::error!(
                kind = ?err.kind(),
                exit_code = err.exit_code(),
                error = %err,
                "命令执行失败"
            );
            output::error(&err);
            ExitCode::from(err.exit_code())
        }
    }
}
