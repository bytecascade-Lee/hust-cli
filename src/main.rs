use std::process::ExitCode;

use clap::Parser;
use hust_cli_rs::cli::CLI;
use hust_cli_rs::{app, output};

#[tokio::main]
async fn main() -> ExitCode {
    let cli = CLI::parse();

    match app::run(cli).await {
        Ok(text) => {
            output::success(&text);
            ExitCode::SUCCESS
        }
        Err(err) => {
            output::error(&err);
            ExitCode::from(err.exit_code())
        }
    }
}
