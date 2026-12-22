use assert_cmd::Command;
use common::app_paths::test_home;

mod common;

#[test]
fn info_prints_build_metadata() {
    let home = test_home();
    let output = Command::cargo_bin("hust")
        .expect("hust 二进制")
        .env("HUST_CLI_HOME", home.path())
        .arg("info")
        .output()
        .expect("运行 hust info");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(
        stdout.contains(env!("CARGO_PKG_VERSION")),
        "stdout: {stdout}"
    );
    for key in [
        "version",
        "commit",
        "commit_time",
        "build_time",
        "target",
        "mode",
    ] {
        let present = stdout
            .lines()
            .filter_map(|line| line.split_once(':'))
            .any(|(name, _)| name.trim() == key);
        assert!(present, "缺少 {key}：{stdout}");
    }
}

#[test]
fn vvv_writes_log_file_and_mirrors_to_stderr() {
    let home = test_home();
    let output = Command::cargo_bin("hust")
        .expect("hust 二进制")
        .env("HUST_CLI_HOME", home.path())
        .args(["-vvv", "info"])
        .output()
        .expect("运行 hust -vvv info");

    assert!(output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("日志已就绪"), "stderr: {stderr}");
    assert!(stderr.contains("[INFO]"), "stderr: {stderr}");

    let log_file = home
        .path()
        .join("logs")
        .join(format!("{}.log", jiff::ZonedDateTime::now().date()));
    let text = std::fs::read_to_string(&log_file).expect("读取当日日志文件");
    assert!(text.contains("日志已就绪"), "log: {text}");
    assert!(text.contains("命令执行成功"), "log: {text}");
}
