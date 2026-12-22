//! 文件凭据存储

use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};

use credential_keeper::secrecy::SecretString;

use crate::auth::store::{Backend, CredentialStore, StoreError};

pub struct FileStore {
    path: PathBuf,
}

impl FileStore {
    pub fn new(config_dir: &Path) -> Self {
        Self {
            path: config_dir.join("credentials.json"),
        }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    fn read_map(&self) -> Result<BTreeMap<String, String>, StoreError> {
        match std::fs::read(&self.path) {
            Ok(bytes) => {
                if bytes.iter().all(u8::is_ascii_whitespace) {
                    return Ok(BTreeMap::new());
                }
                serde_json::from_slice(&bytes).map_err(|e| {
                    StoreError::Backend(format!(
                        "凭据文件 {} 不是有效的 JSON：{e}",
                        self.path.display()
                    ))
                })
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(BTreeMap::new()),
            Err(e) => Err(StoreError::Backend(format!(
                "读取凭据文件 {} 失败：{e}",
                self.path.display()
            ))),
        }
    }

    fn write_map(&self, map: &BTreeMap<String, String>) -> Result<(), StoreError> {
        let parent = self
            .path
            .parent()
            .ok_or_else(|| StoreError::Backend("凭据文件路径没有上级目录".to_owned()))?;
        std::fs::create_dir_all(parent)
            .map_err(|e| StoreError::Backend(format!("创建目录 {} 失败：{e}", parent.display())))?;
        let data = serde_json::to_vec_pretty(map)
            .map_err(|e| StoreError::Backend(format!("序列化凭据失败：{e}")))?;

        let mut tmp = tempfile::NamedTempFile::new_in(parent).map_err(|e| {
            StoreError::Backend(format!("在 {} 创建临时凭据文件失败：{e}", parent.display()))
        })?;
        tmp.write_all(&data)
            .map_err(|e| StoreError::Backend(format!("写入临时凭据文件失败：{e}")))?;
        tmp.as_file()
            .sync_all()
            .map_err(|e| StoreError::Backend(format!("刷新临时凭据文件失败：{e}")))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            tmp.as_file()
                .set_permissions(std::fs::Permissions::from_mode(0o600))
                .map_err(|e| StoreError::Backend(format!("设置凭据文件权限失败：{e}")))?;
        }
        tmp.persist(&self.path).map_err(|e| {
            StoreError::Backend(format!(
                "保存凭据文件 {} 失败：{}",
                self.path.display(),
                e.error
            ))
        })?;
        Ok(())
    }
}

impl CredentialStore for FileStore {
    fn get(&self, key: &str) -> Result<Option<SecretString>, StoreError> {
        Ok(self.read_map()?.get(key).cloned().map(SecretString::from))
    }

    fn set(&self, key: &str, value: &str) -> Result<(), StoreError> {
        let mut map = self.read_map()?;
        map.insert(key.to_owned(), value.to_owned());
        self.write_map(&map)
    }

    fn delete(&self, key: &str) -> Result<(), StoreError> {
        let mut map = self.read_map()?;
        if map.remove(key).is_some() {
            self.write_map(&map)?;
        }
        Ok(())
    }

    fn backend(&self) -> Backend {
        Backend::File
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use credential_keeper::secrecy::ExposeSecret;

    #[test]
    fn file_store_roundtrip_and_delete() {
        let dir = crate::config::app_paths::test_subdir("file_store_roundtrip_and_delete");
        let store = FileStore::new(&dir);

        assert!(store.get("session:cas").expect("读取不存在的键").is_none());
        store.set("session:cas", "{\"v\":1}").expect("写入");
        let value = store.get("session:cas").expect("读取").expect("存在值");
        assert_eq!(value.expose_secret(), "{\"v\":1}");
        assert!(store.path().exists());

        store.delete("session:cas").expect("删除");
        assert!(store.get("session:cas").expect("删除后读取").is_none());
        store.delete("session:cas").expect("重复删除");
    }

    #[test]
    fn file_store_overwrites_existing_value_atomically() {
        let dir = crate::config::app_paths::test_subdir(
            "file_store_overwrites_existing_value_atomically",
        );
        let store = FileStore::new(&dir);
        store.set("session:cas", "old").expect("写入旧值");
        store.set("session:cas", "new").expect("写入新值");
        let value = store.get("session:cas").expect("读取").expect("存在值");
        assert_eq!(value.expose_secret(), "new");

        let entries: Vec<_> = std::fs::read_dir(&dir)
            .expect("读取目录")
            .filter_map(Result::ok)
            .map(|e| e.file_name())
            .collect();
        assert_eq!(entries, vec![std::ffi::OsString::from("credentials.json")]);
    }

    #[test]
    fn file_store_reports_corrupt_json() {
        let dir = crate::config::app_paths::test_subdir("file_store_reports_corrupt_json");
        std::fs::write(dir.join("credentials.json"), b"not json").expect("写入损坏文件");
        let store = FileStore::new(&dir);
        let err = store.get("session:cas").expect_err("应当失败");
        assert!(matches!(err, StoreError::Backend(_)));
    }
}
