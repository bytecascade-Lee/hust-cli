use common::app_paths::test_home;
use common::cli::hust;

mod common;

const LOGO_FIRST_LINE: &str = "██╗  ██╗██╗   ██╗███████╗████████╗     ██████╗██╗     ██╗";
const LOGO_LAST_LINE: &str = "╚═╝  ╚═╝ ╚═════╝ ╚══════╝   ╚═╝        ╚═════╝╚══════╝╚═╝";

fn assert_logo_first(output: &str) {
    assert!(output.starts_with(LOGO_FIRST_LINE), "output: {output}");
    assert!(output.contains(LOGO_LAST_LINE), "output: {output}");
    let description = output
        .find("HUST 校园服务命令行工具")
        .unwrap_or_else(|| panic!("缺少命令描述：{output}"));
    let logo = output
        .find(LOGO_FIRST_LINE)
        .unwrap_or_else(|| panic!("缺少 logo：{output}"));
    assert!(logo < description, "logo 应位于描述之前：{output}");
}

#[test]
fn long_help_starts_with_logo() {
    let home = test_home();
    let output = hust(home.path())
        .args(["--help"])
        .output()
        .expect("运行 hust --help");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_logo_first(&stdout);
    assert!(stdout.contains("Commands:"), "stdout: {stdout}");
}

#[test]
fn help_subcommand_starts_with_logo() {
    let home = test_home();
    let output = hust(home.path())
        .args(["help"])
        .output()
        .expect("运行 hust help");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert_logo_first(&stdout);
    assert!(stdout.contains("Commands:"), "stdout: {stdout}");
}

#[test]
fn missing_command_help_starts_with_logo() {
    let home = test_home();
    let output = hust(home.path()).output().expect("运行 hust");

    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_logo_first(&stderr);
    assert!(stderr.contains("Usage:"), "stderr: {stderr}");
}
