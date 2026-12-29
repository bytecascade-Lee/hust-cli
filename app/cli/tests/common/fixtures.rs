//! 集成测试夹具读取

use std::path::PathBuf;

/// 读取 `resources/tests/<path>` 下的脱敏响应夹具
pub fn fixture(path: &str) -> String {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join("resources")
        .join("tests");
    let full = root.join(path);
    std::fs::read_to_string(&full).unwrap_or_else(|error| {
        panic!("读取测试夹具 {} 失败：{error}", full.display());
    })
}
