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
