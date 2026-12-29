//! 应用路径：项目根目录、用户数据目录与各类子目录

use std::env;
use std::ffi::OsString;
use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

use serde::{Serialize, Serializer};

#[cfg(test)]
use crate::common::sys::TARGET;
#[cfg(test)]
use crate::common::time::now_iso8601;
use crate::config::mode;

/// 项目根目录标记文件
const ROOT_MARKER: &str = "pyproject.toml";

/// 用户目录下的应用数据根目录名
const USER_ROOT_NAME: &str = ".hust-cli";

/// 覆盖用户数据根目录的环境变量
#[cfg(not(test))]
const HOME_ENV: &str = "HUST_CLI_HOME";

/// 运行形态
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AppForm {
    /// 开发态：从源码树运行
    Develop,
    /// 发布态
    Production,
}

impl fmt::Display for AppForm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Develop => f.write_str("Develop"),
            Self::Production => f.write_str("Production"),
        }
    }
}

impl Serialize for AppForm {
    /// 对外恒为 `Display`
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl AppForm {
    /// 文件名安全标识
    pub const fn slug(self) -> &'static str {
        match self {
            Self::Develop => "develop",
            Self::Production => "production",
        }
    }
}

/// 路径结构体
#[derive(Debug, Serialize)]
pub struct AppPaths {
    form: AppForm,
    binary_path: PathBuf,
    root_dir: PathBuf,
    user_root_dir: PathBuf,
    config_dir: PathBuf,
    data_dir: PathBuf,
    cache_dir: PathBuf,
    temp_dir: PathBuf,
    logs_dir: PathBuf,
    resources_dir: PathBuf,
}

/// 懒加载单例
static PATHS: LazyLock<AppPaths> = LazyLock::new(|| {
    let form = detect_form();
    let binary_path = detect_binary_path();
    let root_dir = detect_root_dir(form, &binary_path);
    let user_root_dir = detect_user_root(&root_dir, form);

    #[cfg(test)]
    record_test_run(&user_root_dir);

    build_paths(form, &binary_path, &root_dir, &user_root_dir)
});

/// 运行形态检测
fn detect_form() -> AppForm {
    if mode::IS_PROD {
        AppForm::Production
    } else {
        AppForm::Develop
    }
}

/// 当前可执行文件路径
fn detect_binary_path() -> PathBuf {
    env::current_exe().unwrap_or_else(|_| PathBuf::from("hust"))
}

/// 根据运行形态确定项目/软件根目录
///
/// 开发态向上查找包含 `pyproject.toml` 的目录；发布态取可执行文件所在目录。
fn detect_root_dir(form: AppForm, binary_path: &Path) -> PathBuf {
    let exe_dir = binary_path
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));

    match form {
        AppForm::Develop => exe_dir
            .ancestors()
            .filter(|dir| !dir.as_os_str().is_empty())
            .find(|dir| dir.join(ROOT_MARKER).is_file())
            .map(Path::to_path_buf)
            .expect("无法找到项目根目录：未找到 pyproject.toml"),
        AppForm::Production => exe_dir.to_path_buf(),
    }
}

/// 解析用户数据根目录：`HUST_CLI_HOME` > 开发态项目 `data` > 发布态 `~/.hust-cli`
#[cfg(not(test))]
fn detect_user_root(root_dir: &Path, form: AppForm) -> PathBuf {
    if let Some(home) = env::var_os(HOME_ENV).filter(|value| !value.is_empty()) {
        return PathBuf::from(home);
    }
    default_user_root(form, root_dir)
}

/// 测试态统一放到项目 `data/tests/test-<uuid[..8]>`
#[cfg(test)]
fn detect_user_root(root_dir: &Path, _form: AppForm) -> PathBuf {
    root_dir.join("data/tests").join(format!(
        "test-{}",
        &TEST_RUN_ID.as_str()[..TEST_RUN_ID_SHORT_LEN]
    ))
}

/// 按运行形态解析默认用户数据根目录
fn default_user_root(form: AppForm, root_dir: &Path) -> PathBuf {
    match form {
        AppForm::Develop => root_dir.join("data"),
        AppForm::Production => dirs::home_dir()
            .map(|home| home.join(USER_ROOT_NAME))
            .expect("无法确定用户主目录，可通过 HUST_CLI_HOME 指定数据目录"),
    }
}

/// 测试态一次测试运行的标识
#[cfg(test)]
static TEST_RUN_ID: LazyLock<String> = LazyLock::new(|| uuid::Uuid::new_v4().to_string());

/// 测试目录名中保留的 UUID 字符数
#[cfg(test)]
const TEST_RUN_ID_SHORT_LEN: usize = 8;

/// 测试态数据目录的整体路径（不含 `config` / `data` 子目录）
#[cfg(test)]
pub fn test_run_dir() -> &'static Path {
    &PATHS.user_root_dir
}

/// 测试态各用例独立子目录，位于本次测试运行目录下
#[cfg(test)]
pub fn test_subdir(name: &str) -> PathBuf {
    let dir = data_dir().join(name);
    std::fs::create_dir_all(&dir).expect("创建测试数据子目录");
    dir
}

/// 测试运行元数据的自述文件（`test.json`）
#[cfg(test)]
#[derive(Serialize)]
struct TestRun {
    /// 运行标识，完整 uuid
    run_id: &'static str,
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
#[cfg(test)]
fn record_test_run(test_dir: &Path) {
    let record = TestRun {
        run_id: TEST_RUN_ID.as_str(),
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

/// 路径统一使用 `/`，便于跨平台记录与比对
#[cfg(test)]
fn to_slash(path: &Path) -> String {
    path.to_string_lossy().replace('\\', "/")
}

/// 按给定根目录构造路径结构，便于单元测试
fn build_paths(
    form: AppForm,
    binary_path: &Path,
    root_dir: &Path,
    user_root_dir: &Path,
) -> AppPaths {
    AppPaths {
        form,
        binary_path: binary_path.to_path_buf(),
        root_dir: root_dir.to_path_buf(),
        user_root_dir: user_root_dir.to_path_buf(),
        config_dir: user_root_dir.join("config"),
        data_dir: user_root_dir.join("data"),
        cache_dir: user_root_dir.join("cache"),
        temp_dir: user_root_dir.join("temp"),
        logs_dir: user_root_dir.join("logs"),
        resources_dir: match form {
            AppForm::Develop => root_dir.join("resources"),
            AppForm::Production => root_dir.to_path_buf(),
        },
    }
}

/// 原子写入文件：同目录创建临时文件，写完并刷新后重命名覆盖目标
///
/// Unix 下临时文件权限设置为 `0600`。
pub fn write_atomic(path: &Path, data: &[u8]) -> io::Result<()> {
    let parent = path
        .parent()
        .filter(|dir| !dir.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;

    let file_name = path
        .file_name()
        .map_or_else(|| OsString::from("hust"), OsString::from);
    let mut temp_name = OsString::from(".");
    temp_name.push(&file_name);
    temp_name.push(format!(".{}.tmp", uuid::Uuid::new_v4().simple()));
    let temp_path = parent.join(temp_name);

    let result = write_temp_and_rename(&temp_path, path, data);
    if result.is_err() {
        let _ = fs::remove_file(&temp_path);
    }
    result
}

/// 写入临时文件并重命名到目标路径
fn write_temp_and_rename(temp_path: &Path, target: &Path, data: &[u8]) -> io::Result<()> {
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(temp_path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(fs::Permissions::from_mode(0o600))?;
    }
    file.write_all(data)?;
    file.sync_all()?;
    drop(file);
    fs::rename(temp_path, target)
}

/// 获取当前可执行文件路径
pub fn binary_path() -> &'static Path {
    &PATHS.binary_path
}

/// 获取项目/软件根目录
pub fn root_dir() -> &'static Path {
    &PATHS.root_dir
}

/// 获取用户数据根目录
pub fn user_root_dir() -> &'static Path {
    &PATHS.user_root_dir
}

/// 获取配置目录
pub fn config_dir() -> &'static Path {
    &PATHS.config_dir
}

/// 获取数据目录
pub fn data_dir() -> &'static Path {
    &PATHS.data_dir
}

/// 获取缓存目录
pub fn cache_dir() -> &'static Path {
    &PATHS.cache_dir
}

/// 获取临时文件目录
pub fn temp_dir() -> &'static Path {
    &PATHS.temp_dir
}

/// 获取日志目录
pub fn logs_dir() -> &'static Path {
    &PATHS.logs_dir
}

/// 获取资源文件根目录
pub fn resources_dir() -> &'static Path {
    &PATHS.resources_dir
}

/// 获取当前运行形态
pub fn current_form() -> AppForm {
    PATHS.form
}

/// 获取路径快照
pub fn paths() -> &'static AppPaths {
    &PATHS
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_develop_root_by_pyproject_toml() {
        let root = test_subdir("detect_develop_root").join("project");
        let exe = root.join("target").join("debug").join("hust.exe");
        std::fs::create_dir_all(exe.parent().expect("exe 父目录")).expect("创建 exe 目录");
        std::fs::write(root.join("pyproject.toml"), "[project]\nname = \"test\"\n")
            .expect("写入 pyproject.toml");

        assert_eq!(detect_root_dir(AppForm::Develop, &exe), root);
    }

    #[test]
    fn test_paths_live_under_project_data_tests() {
        let run_dir = test_run_dir();
        let expected_parent = root_dir().join("data").join("tests");
        assert!(
            run_dir.starts_with(&expected_parent),
            "测试目录应在 {} 下：{}",
            expected_parent.display(),
            run_dir.display()
        );
        let name = run_dir.file_name().expect("测试目录名").to_string_lossy();
        assert!(name.starts_with("test-"), "测试目录名：{name}");
        assert_eq!(name.len(), "test-".len() + TEST_RUN_ID_SHORT_LEN);
        assert!(run_dir.join("test.json").is_file(), "应写入 test.json");
    }

    #[test]
    fn detect_production_root_is_binary_dir() {
        let exe = Path::new("some").join("bin").join("hust");
        assert_eq!(
            detect_root_dir(AppForm::Production, &exe),
            Path::new("some").join("bin")
        );
    }

    #[test]
    fn build_paths_places_user_files_under_user_root() {
        let user_root = Path::new("/tmp/hust-cli-home");
        let root_dir = Path::new("/tmp/project");
        let binary = root_dir.join("target").join("debug").join("hust");
        let paths = build_paths(AppForm::Develop, &binary, root_dir, user_root);

        assert_eq!(paths.form, AppForm::Develop);
        assert_eq!(paths.binary_path, binary);
        assert_eq!(paths.root_dir, root_dir);
        assert_eq!(paths.user_root_dir, user_root);
        assert_eq!(paths.config_dir, user_root.join("config"));
        assert_eq!(paths.data_dir, user_root.join("data"));
        assert_eq!(paths.cache_dir, user_root.join("cache"));
        assert_eq!(paths.temp_dir, user_root.join("temp"));
        assert_eq!(paths.logs_dir, user_root.join("logs"));
        assert_eq!(paths.resources_dir, root_dir.join("resources"));
    }

    #[test]
    fn develop_user_root_is_project_data() {
        let root_dir = Path::new("/tmp/project");
        assert_eq!(
            default_user_root(AppForm::Develop, root_dir),
            root_dir.join("data")
        );
    }

    #[test]
    fn write_atomic_overwrites_and_cleans_temp_files() {
        let dir = test_subdir("write_atomic_overwrites_and_cleans_temp_files");
        let target = dir.join("nested").join("file.txt");

        write_atomic(&target, b"old").expect("首次写入");
        write_atomic(&target, b"new").expect("覆盖写入");
        assert_eq!(fs::read(&target).expect("读取目标文件"), b"new");

        let entries: Vec<_> = fs::read_dir(target.parent().expect("目标父目录"))
            .expect("读取目录")
            .filter_map(Result::ok)
            .map(|entry| entry.file_name())
            .collect();
        assert_eq!(entries, vec![OsString::from("file.txt")]);
    }

    #[test]
    fn production_resources_dir_uses_root_dir() {
        let user_root = Path::new("/tmp/hust-cli-home");
        let root_dir = Path::new("/tmp/bin");
        let binary = root_dir.join("hust");
        let paths = build_paths(AppForm::Production, &binary, root_dir, user_root);

        assert_eq!(paths.form, AppForm::Production);
        assert_eq!(paths.resources_dir, root_dir);
    }

    #[test]
    fn form_display_slug_and_serialize() {
        assert_eq!(AppForm::Develop.to_string(), "Develop");
        assert_eq!(AppForm::Production.to_string(), "Production");
        assert_eq!(AppForm::Develop.slug(), "develop");
        assert_eq!(AppForm::Production.slug(), "production");

        let develop = serde_json::to_string(&AppForm::Develop).expect("序列化开发态");
        let production = serde_json::to_string(&AppForm::Production).expect("序列化发布态");
        assert_eq!(develop, "\"Develop\"");
        assert_eq!(production, "\"Production\"");
    }
}
