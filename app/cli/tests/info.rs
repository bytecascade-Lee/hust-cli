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
        "版本",
        "模式",
        "操作系统",
        "架构",
        "目标三元组",
        "构建时间",
        "提交信息",
        "提交时间",
    ] {
        assert!(stdout.contains(key), "缺少 {key}：{stdout}");
    }
}

#[test]
fn info_supports_json_output() {
    let home = test_home();
    let output = Command::cargo_bin("hust")
        .expect("hust 二进制")
        .env("HUST_CLI_HOME", home.path())
        .args(["info", "--json"])
        .output()
        .expect("运行 hust info --json");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    let value: serde_json::Value = serde_json::from_str(&stdout).expect("JSON 输出");
    assert_eq!(value["schema"], 1);
    assert_eq!(value["command"], "info");
    assert_eq!(value["ok"], true);
    assert_eq!(value["data"]["title"], "构建信息");
    assert_eq!(value["meta"]["source"], "local");
    assert!(value["meta"]["fetched_at"].is_string());
    let entries = value["data"]["entries"].as_array().expect("entries 数组");
    let labels: Vec<_> = entries
        .iter()
        .map(|entry| entry["label"].as_str().expect("label 字符串"))
        .collect();
    assert_eq!(
        labels,
        [
            "版本",
            "模式",
            "操作系统",
            "架构",
            "目标三元组",
            "构建时间",
            "提交信息",
            "提交时间"
        ]
    );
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

#[test]
fn json_mode_keeps_verbose_logs_out_of_stderr() {
    let home = test_home();
    let output = Command::cargo_bin("hust")
        .expect("hust 二进制")
        .env("HUST_CLI_HOME", home.path())
        .args(["-vvv", "--json", "info"])
        .output()
        .expect("运行 hust -vvv --json info");

    assert!(output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!stderr.contains("[INFO]"), "stderr: {stderr}");
    let stdout = String::from_utf8_lossy(&output.stdout);
    serde_json::from_str::<serde_json::Value>(&stdout).expect("stdout 应为合法 JSON");
}
