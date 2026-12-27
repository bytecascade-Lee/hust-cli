use std::process::ExitCode;

use clap::Parser;
use hust_cli_rs::cli::CLI;
use hust_cli_rs::{app, console, logger, output};

#[tokio::main]
async fn main() -> ExitCode {
    let _ = console::init();
    let cli = CLI::parse();
    let command_id = cli.command.id();
    let source = cli.command.source();
    let format = output::Format::from_json(cli.json);
    let no_color = cli.no_color;
    logger::init(cli.verbose, cli.json);

    match app::run(cli).await {
        Ok(result) => {
            tracing::info!(command = command_id, "命令执行成功");
            output::success(&result, format, command_id, source, no_color);
            ExitCode::SUCCESS
        }
        Err(err) => {
            tracing::error!(
                kind = ?err.kind(),
                exit_code = err.exit_code(),
                error = %err,
                "命令执行失败"
            );
            output::error(&err, format, Some(command_id), no_color);
            ExitCode::from(err.exit_code())
        }
    }
}
