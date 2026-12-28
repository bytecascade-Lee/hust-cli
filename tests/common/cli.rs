//! 集成测试 CLI 启动辅助

use std::path::Path;

use assert_cmd::Command;

/// 构造指向独立 `HUST_CLI_HOME` 的 hust 命令
pub fn hust(home: &Path) -> Command {
    let mut cmd = Command::cargo_bin("hust").expect("hust 二进制");
    cmd.env("HUST_CLI_HOME", home);
    cmd
}
