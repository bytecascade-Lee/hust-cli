use assert_cmd::Command;
use common::app_paths::test_home;

mod common;

fn hust(home: &std::path::Path) -> Command {
    let mut cmd = Command::cargo_bin("hust").expect("hust 二进制");
    cmd.env("HUST_CLI_HOME", home);
    cmd
}

#[test]
fn help_lists_auth_commands() {
    let home = test_home();
    let output = hust(home.path())
        .args(["--help"])
        .output()
        .expect("运行 hust");
    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("auth"));
    assert!(stdout.contains("--dump-dir"), "stdout: {stdout}");
}

#[test]
fn status_without_session_is_auth_required() {
    let home = test_home();
    let output = hust(home.path())
        .args(["auth", "status"])
        .output()
        .expect("运行 hust");

    assert_eq!(output.status.code(), Some(3));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("错误：未登录"), "stderr: {stderr}");
    assert!(stderr.contains("hust auth login"), "stderr: {stderr}");
}

#[test]
fn logout_is_idempotent() {
    let home = test_home();
    let output = hust(home.path())
        .args(["auth", "logout"])
        .output()
        .expect("运行 hust");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("已退出登录。"), "stdout: {stdout}");
    assert!(!home.path().join("config").join("credentials.json").exists());
}

#[test]
fn json_output_for_local_command() {
    let home = test_home();
    let output = hust(home.path())
        .args(["--json", "auth", "logout"])
        .output()
        .expect("运行 hust");

    assert!(output.status.success());
    let value: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("stdout 应为 JSON");
    assert_eq!(value["schema"], 1);
    assert_eq!(value["command"], "auth.logout");
    assert_eq!(value["ok"], true);
    assert_eq!(value["data"]["level"], "success");
    assert_eq!(value["data"]["message"], "已退出登录。");
    assert_eq!(value["meta"]["source"], "local");
}

#[test]
fn json_error_goes_to_stderr() {
    let home = test_home();
    let output = hust(home.path())
        .args(["--json", "auth", "status"])
        .output()
        .expect("运行 hust");

    assert_eq!(output.status.code(), Some(3));
    assert!(output.stdout.is_empty());
    let value: serde_json::Value =
        serde_json::from_slice(&output.stderr).expect("stderr 应为 JSON");
    assert_eq!(value["schema"], 1);
    assert_eq!(value["command"], "auth.status");
    assert_eq!(value["ok"], false);
    assert_eq!(value["error"]["kind"], "auth_required");
    assert_eq!(value["error"]["message"], "未登录");
    assert!(value["error"]["hint"].is_string());
}

#[test]
fn qr_save_writes_png_and_prints_info() {
    let home = test_home();
    let out_path = home.path().join("nested").join("qr.png");
    let output = hust(home.path())
        .args([
            "auth",
            "qr",
            "--save",
            "--out",
            out_path.to_str().expect("路径为 UTF-8"),
        ])
        .output()
        .expect("运行 hust");

    assert!(
        output.status.success(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("UUID"), "stdout: {stdout}");
    assert!(stdout.contains("二维码图片"), "stdout: {stdout}");
    assert!(stdout.contains("hust auth qr --uuid "), "stdout: {stdout}");
    assert!(stdout.contains("过期时间"), "stdout: {stdout}");
    assert!(
        stdout.contains(&out_path.to_string_lossy().to_string()),
        "stdout: {stdout}"
    );

    let bytes = std::fs::read(&out_path).expect("二维码 PNG 存在");
    assert_eq!(&bytes[..8], &[137, 80, 78, 71, 13, 10, 26, 10]);
}

#[test]
fn qr_without_mode_is_usage_error() {
    let home = test_home();
    let output = hust(home.path())
        .args(["auth", "qr"])
        .output()
        .expect("运行 hust");

    assert_eq!(output.status.code(), Some(2));
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("错误：需要指定"), "stderr: {stderr}");
}

#[test]
fn qr_uuid_rejects_malformed_uuid() {
    let home = test_home();
    let output = hust(home.path())
        .args(["auth", "qr", "--uuid", "not-a-uuid"])
        .output()
        .expect("运行 hust");

    assert_eq!(output.status.code(), Some(2));
}

#[test]
fn login_without_terminal_returns_interactive_error() {
    let home = test_home();
    let output = hust(home.path())
        .args(["auth", "login"])
        .output()
        .expect("运行 hust");

    assert_eq!(output.status.code(), Some(3));
    assert!(output.stdout.is_empty());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("不是终端"), "stderr: {stderr}");
    assert!(stderr.contains("hust auth qr --save"), "stderr: {stderr}");
}
