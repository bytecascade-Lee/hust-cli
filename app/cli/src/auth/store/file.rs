//! 文件凭据存储

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use secrecy::SecretString;

use crate::auth::store::{CredentialStore, StoreError};
use crate::config;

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
        config::read_json_or_default(&self.path, "凭据").map_err(StoreError::Backend)
    }

    fn write_map(&self, map: &BTreeMap<String, String>) -> Result<(), StoreError> {
        config::write_json_pretty(&self.path, map, "凭据").map_err(StoreError::Backend)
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use secrecy::ExposeSecret;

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
