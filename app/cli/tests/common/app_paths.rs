//! 集成测试版 `app_paths`
//!
//! 集成测试无法拿到库内 `#[cfg(test)]` 的测试目录，因此这里复制同一套规则：
//! 每次分配项目 `data/tests/test-<uuid[..8]>`，并写入 `test.json`。
//! 修改库内 `app/cli/src/config/app_paths.rs` 的测试目录或 `test.json` 结构时需同步本文件。

use std::env;
use std::path::{Path, PathBuf};

use hust_cli_rs::common::sys::TARGET;
use hust_cli_rs::common::time::now_iso8601;
use serde::Serialize;
use uuid::Uuid;

/// 项目根目录标记文件
const ROOT_MARKER: &str = "pyproject.toml";

/// 测试目录名中保留的 UUID 字符数
const TEST_RUN_ID_SHORT_LEN: usize = 8;

/// 单个测试使用的持久化数据根目录
///
/// 不实现 `Drop`，测试结束后不会自动删除
pub struct TestHome {
    path: PathBuf,
}

impl TestHome {
    /// 数据根目录路径
    pub fn path(&self) -> &Path {
        &self.path
    }
}

/// 分配一个独立的 `data/tests/test-<uuid[..8]>` 目录并写入测试记录
pub fn test_home() -> TestHome {
    let run_id = Uuid::new_v4().to_string();
    let root_dir = detect_root_dir();
    let test_dir = root_dir
        .join("data")
        .join("tests")
        .join(format!("test-{}", &run_id[..TEST_RUN_ID_SHORT_LEN]));

    std::fs::create_dir_all(&test_dir).expect("创建测试数据目录");
    record_test_run(&run_id, &test_dir);

    TestHome { path: test_dir }
}

/// 从当前测试进程可执行文件向上查找含 `pyproject.toml` 的项目根目录
fn detect_root_dir() -> PathBuf {
    let exe = env::current_exe().expect("无法获取当前可执行文件路径");
    let exe_dir = exe
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    exe_dir
        .ancestors()
        .filter(|dir| !dir.as_os_str().is_empty())
        .find(|dir| dir.join(ROOT_MARKER).is_file())
        .map(Path::to_path_buf)
        .expect("无法找到项目根目录：未找到 pyproject.toml")
}

/// 测试运行元数据的自述文件（`test.json`）
#[derive(Serialize)]
struct TestRun {
    /// 运行标识，完整 uuid
    run_id: String,
    /// 目录名，供 `data/tests/tests.jsonl` 关联
    dir_name: String,
    /// 目录的绝对路径
    test_dir: String,
    /// 目录生成的时刻，规范 ISO 8601
    started_at: String,
    /// 编译目标三元组
    target: &'static str,
    pid: u32,
    exe: Option<String>,
    /// 测试进程的 argv
    argv: Vec<String>,
}

/// 向测试数据目录写一次 `test.json`
fn record_test_run(run_id: &str, test_dir: &Path) {
    let record = TestRun {
        run_id: run_id.to_owned(),
        dir_name: test_dir
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned()),
        test_dir: to_slash(test_dir),
        started_at: now_iso8601(),
        target: TARGET,
        pid: std::process::id(),
        exe: env::current_exe().ok().map(|exe| to_slash(&exe)),
        argv: env::args().skip(1).collect(),
    };

    let Ok(bytes) = serde_json::to_vec_pretty(&record) else {
        return;
    };
    let file = test_dir.join("test.json");
    if let Err(error) =
        std::fs::create_dir_all(test_dir).and_then(|()| std::fs::write(&file, &bytes))
    {
        eprintln!("写入测试元数据失败，已忽略: {} ({error})", to_slash(&file));
    }
}

/// 路径统一使用 `/`
fn to_slash(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}
