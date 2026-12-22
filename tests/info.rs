use assert_cmd::Command;

#[test]
fn info_prints_build_metadata() {
    let output = Command::cargo_bin("hust")
        .expect("hust 二进制")
        .arg("info")
        .output()
        .expect("运行 hust info");

    assert!(output.status.success());
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains(&format!("版本：{}", env!("CARGO_PKG_VERSION"))));
    assert!(stdout.contains("目标："));
    assert!(stdout.contains("系统："));
    assert!(stdout.contains("架构："));
    assert!(stdout.contains("分支："));
    assert!(stdout.contains("提交："));
    assert!(stdout.contains("提交时间："));
    assert!(stdout.contains("构建时间："));
}
