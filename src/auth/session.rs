//! CAS 会话模型与持久化

use credential_keeper::secrecy::ExposeSecret;
use jiff::Timestamp;
use serde::{Deserialize, Serialize};

use crate::auth::one::UserInfo;
use crate::auth::store::{CredentialStore, StoreError};
use crate::common::time::{self, timestamp_iso8601};
use crate::state::cookies::CookieJar;

/// 凭据存储中会话对应的键
pub const SESSION_KEY: &str = "session:cas";
pub const SESSION_VERSION: u32 = 2;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CasSession {
    pub version: u32,

    #[serde(with = "timestamp_iso8601")]
    pub saved_at: Timestamp,

    pub cookies: CookieJar,

    /// 登录时获取并在本地缓存的用户基本信息
    #[serde(default)]
    pub user_info: Option<UserInfo>,
}

impl CasSession {
    /// 会话过期时间：取所有 Cookie 中最早的过期时间；无过期时间则为 `None`
    pub fn expired_at(&self) -> Option<Timestamp> {
        self.cookies.earliest_expiry()
    }
}

/// 保存 Cookie 与用户信息为 CAS 会话
pub fn save(
    store: &dyn CredentialStore,
    cookies: &CookieJar,
    user_info: Option<UserInfo>,
) -> Result<CasSession, StoreError> {
    let mut cookies = cookies.clone();
    cookies.remove_expired(time::now());
    let session = CasSession {
        version: SESSION_VERSION,
        saved_at: time::now(),
        cookies,
        user_info,
    };
    let json = serde_json::to_string(&session)
        .map_err(|e| StoreError::Backend(format!("序列化会话失败：{e}")))?;
    store.set(SESSION_KEY, &json)?;
    Ok(session)
}

/// 读取已保存的 CAS 会话
pub fn load(store: &dyn CredentialStore) -> Result<Option<CasSession>, StoreError> {
    let Some(secret) = store.get(SESSION_KEY)? else {
        return Ok(None);
    };
    let session: CasSession = serde_json::from_str(secret.expose_secret())
        .map_err(|e| StoreError::Backend(format!("已保存的会话不是有效的 JSON：{e}")))?;
    Ok(Some(session))
}

/// 仅更新会话 Cookie，保留已保存的用户信息
pub fn update_cookies(
    store: &dyn CredentialStore,
    cookies: &CookieJar,
) -> Result<CasSession, StoreError> {
    let user_info = load(store)?.and_then(|session| session.user_info);
    save(store, cookies, user_info)
}

/// 删除已保存的 CAS 会话
pub fn clear(store: &dyn CredentialStore) -> Result<(), StoreError> {
    store.delete(SESSION_KEY)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::store::file::FileStore;
    use url::Url;

    fn sample_user() -> UserInfo {
        UserInfo {
            name: Some("张三".to_owned()),
            id_number: Some("U000000001".to_owned()),
            identity: Some("本科生".to_owned()),
            unit: Some("示例学院".to_owned()),
            sex: Some("男".to_owned()),
            email: None,
            mobile: None,
        }
    }

    #[test]
    fn session_round_trips_through_file_store() {
        let dir = crate::config::app_paths::test_subdir("session_round_trips_through_file_store");
        let store = FileStore::new(&dir);
        let mut jar = CookieJar::new();
        jar.ingest_set_cookie_at(
            &Url::parse("https://pass.hust.edu.cn/cas/login").expect("解析 URL"),
            "TGC=ticket; Path=/; HttpOnly; Max-Age=3600",
            time::now(),
        );

        let saved = save(&store, &jar, Some(sample_user())).expect("保存会话");
        assert_eq!(saved.version, SESSION_VERSION);

        let loaded = load(&store).expect("读取会话").expect("会话存在");
        assert_eq!(loaded.version, SESSION_VERSION);
        assert_eq!(loaded.cookies.cookies.len(), 1);
        let cookie = &loaded.cookies.cookies[0];
        assert_eq!(cookie.name, "TGC");
        assert_eq!(cookie.value, "ticket");
        assert_eq!(cookie.domain, "pass.hust.edu.cn");
        assert!(cookie.http_only);
        assert!(loaded.expired_at().is_some());
        assert_eq!(loaded.user_info, Some(sample_user()));

        clear(&store).expect("清除会话");
        assert!(load(&store).expect("读取会话").is_none());
    }

    #[test]
    fn old_session_without_user_info_still_loads() {
        let dir =
            crate::config::app_paths::test_subdir("old_session_without_user_info_still_loads");
        let store = FileStore::new(&dir);
        let old = r#"{
            "version": 1,
            "saved_at": "2026-12-20T17:59:14.563Z",
            "cookies": {"cookies": []}
        }"#;
        store.set(SESSION_KEY, old).expect("写入旧版会话");

        let loaded = load(&store).expect("读取旧版会话").expect("会话存在");
        assert_eq!(loaded.version, 1);
        assert!(loaded.user_info.is_none());
    }

    #[test]
    fn update_cookies_preserves_user_info() {
        let dir = crate::config::app_paths::test_subdir("update_cookies_preserves_user_info");
        let store = FileStore::new(&dir);
        let mut jar = CookieJar::new();
        jar.ingest_set_cookie_at(
            &Url::parse("https://pass.hust.edu.cn/cas/login").expect("解析 URL"),
            "TGC=ticket; Path=/",
            time::now(),
        );
        save(&store, &jar, Some(sample_user())).expect("保存会话");

        jar.ingest_set_cookie_at(
            &Url::parse("https://one.hust.edu.cn/").expect("解析 URL"),
            "accessToken=new-token; Path=/",
            time::now(),
        );
        let updated = update_cookies(&store, &jar).expect("更新会话");

        assert_eq!(updated.user_info, Some(sample_user()));
        let loaded = load(&store).expect("读取会话").expect("会话存在");
        assert_eq!(loaded.user_info, Some(sample_user()));
        assert_eq!(loaded.cookies.cookies.len(), 2);
        assert!(
            loaded
                .cookies
                .cookies
                .iter()
                .any(|cookie| cookie.name == "accessToken" && cookie.value == "new-token")
        );
    }

    #[test]
    fn load_missing_returns_none() {
        let dir = crate::config::app_paths::test_subdir("load_missing_returns_none");
        let store = FileStore::new(&dir);
        assert!(load(&store).expect("读取会话").is_none());
    }
}
