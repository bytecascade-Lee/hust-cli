//! 生成 hust CLI 的命令参考、shell 补全与 man page

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Command, CommandFactory, Parser};
use clap_complete::aot::{Generator, Shell, generate as generate_completion};
use hust_cli_rs::cli::CLI;

const BIN_NAME: &str = "hust";
const MARKDOWN_HEADER: &str = "<!-- 本文件由 `just code` 自动生成，请勿手动编辑。 -->\n\n";
const COMPLETION_SHELLS: [Shell; 4] = [Shell::Bash, Shell::Zsh, Shell::Fish, Shell::PowerShell];

#[derive(Debug, Parser)]
#[command(
    name = "hust-cli-docgen",
    about = "生成 hust CLI 的文档、补全与 man page"
)]
struct Args {
    /// 输出的 Markdown 命令参考路径（必须为绝对路径）
    #[arg(long, value_name = "FILE", value_parser = parse_absolute_path)]
    markdown: PathBuf,

    /// 输出 shell 补全脚本的目录（必须为绝对路径）
    #[arg(long, value_name = "DIR", value_parser = parse_absolute_path)]
    completions: PathBuf,

    /// 输出 man page 的目录（必须为绝对路径）
    #[arg(long, value_name = "DIR", value_parser = parse_absolute_path)]
    man: PathBuf,
}

fn parse_absolute_path(value: &str) -> Result<PathBuf, String> {
    let path = PathBuf::from(value);
    if path.is_absolute() {
        Ok(path)
    } else {
        Err(format!("路径必须为绝对路径：{value}"))
    }
}

fn main() -> ExitCode {
    let args = Args::parse();
    match generate(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("docgen 失败：{error}");
            ExitCode::FAILURE
        }
    }
}

fn generate(args: &Args) -> io::Result<()> {
    let command = build_command();
    write_markdown(&args.markdown, &command)?;
    write_completions(&args.completions, &command)?;
    write_man_pages(&args.man, &command)?;
    Ok(())
}

fn build_command() -> Command {
    CLI::command()
        .name(BIN_NAME)
        .before_help(None::<&'static str>)
        .before_long_help(None::<&'static str>)
}

fn render_markdown(command: &Command) -> String {
    let options = clapdown::Options::new()
        .flavor(clapdown::Flavor::CommonMark)
        .table_of_contents(true)
        .metadata(false)
        .title("hust 命令参考")
        .footer(false);
    let mut markdown = clapdown::render(command, &options);
    if !markdown.ends_with('\n') {
        markdown.push('\n');
    }
    format!("{MARKDOWN_HEADER}{markdown}")
}

fn write_markdown(path: &Path, command: &Command) -> io::Result<()> {
    let markdown = render_markdown(command);
    write_if_changed(path, markdown.as_bytes())
}

fn write_completions(dir: &Path, command: &Command) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    for shell in COMPLETION_SHELLS {
        let mut buffer = Vec::new();
        generate_completion(shell, &mut command.clone(), BIN_NAME, &mut buffer);
        let path = dir.join(shell.file_name(BIN_NAME));
        write_if_changed(&path, &buffer)?;
    }
    Ok(())
}

fn write_man_pages(dir: &Path, command: &Command) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    clap_mangen::generate_to(command.clone(), dir)
}

fn write_if_changed(path: &Path, data: &[u8]) -> io::Result<()> {
    if fs::read(path).is_ok_and(|existing| existing == data) {
        return Ok(());
    }
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::write(path, data)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn absolute_paths_are_accepted() {
        let base = std::env::temp_dir();
        let args = Args::try_parse_from([
            "hust-cli-docgen",
            "--markdown",
            base.join("reference.md").to_str().expect("UTF-8 路径"),
            "--completions",
            base.join("completions").to_str().expect("UTF-8 路径"),
            "--man",
            base.join("man").to_str().expect("UTF-8 路径"),
        ])
        .expect("绝对路径应被接受");

        assert_eq!(args.markdown, base.join("reference.md"));
        assert_eq!(args.completions, base.join("completions"));
        assert_eq!(args.man, base.join("man"));
    }

    #[test]
    fn relative_paths_are_rejected() {
        let base = std::env::temp_dir();
        let error = Args::try_parse_from([
            "hust-cli-docgen",
            "--markdown",
            "docs/cli/reference.md",
            "--completions",
            base.join("completions").to_str().expect("UTF-8 路径"),
            "--man",
            base.join("man").to_str().expect("UTF-8 路径"),
        ])
        .expect_err("相对路径应被拒绝");

        assert!(error.to_string().contains("绝对路径"), "{error}");
    }

    #[test]
    fn markdown_contains_commands_without_logo() {
        let command = build_command();
        let markdown = render_markdown(&command);

        assert!(markdown.starts_with(MARKDOWN_HEADER), "{markdown}");
        assert!(markdown.contains("hust 命令参考"), "{markdown}");
        assert!(markdown.contains("volunteer"), "{markdown}");
        assert!(markdown.contains("grade"), "{markdown}");
        assert!(markdown.contains("auth"), "{markdown}");
        assert!(!markdown.contains("██"), "logo 不应写入命令参考");
    }

    #[test]
    fn completion_is_not_empty() {
        let mut command = build_command();
        let mut output = Vec::new();
        generate_completion(Shell::Bash, &mut command, BIN_NAME, &mut output);

        let text = String::from_utf8(output).expect("补全脚本应为 UTF-8");
        assert!(text.contains(BIN_NAME), "{text}");
        assert!(text.contains("volunteer"), "{text}");
    }

    #[test]
    fn man_page_renders() {
        let command = build_command();
        let mut output = Vec::new();
        clap_mangen::Man::new(command)
            .render(&mut output)
            .expect("渲染 man page");

        let text = String::from_utf8(output).expect("man page 应为 UTF-8");
        assert!(text.contains(".TH"), "{text}");
        assert!(text.contains(BIN_NAME), "{text}");
    }
}
