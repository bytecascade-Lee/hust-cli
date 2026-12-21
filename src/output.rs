//! 终端输出
//!
//! `--json` 目前仅保留命令行开关占位，暂未实现 JSON 输出。

use crate::error::AppError;

/// 输出命令成功结果到标准输出
pub fn success(text: &str) {
    if !text.is_empty() {
        println!("{text}");
    }
}

/// 输出错误与提示到标准错误
pub fn error(err: &AppError) {
    eprintln!("错误：{}", err.message());
    if let Some(hint) = err.hint() {
        eprintln!("提示：{hint}");
    }
}
