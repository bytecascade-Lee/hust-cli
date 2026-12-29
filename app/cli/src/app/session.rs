//! 会话执行上下文：加载已保存会话并在 Cookie 变化时回写

use std::path::Path;

use super::open_store;
use crate::auth::session::{self as cas_session, CasSession};
use crate::auth::store::file::FileStore;
use crate::auth::store::{self as auth_store, CredentialStore};
use crate::error::AppError;
use crate::state::cookies::CookieJar;
use crate::state::http::HttpClient;

/// 读取已保存的 CAS 会话；未登录时返回统一的认证错误
pub(crate) fn require(store: &dyn CredentialStore) -> Result<CasSession, AppError> {
    cas_session::load(store)
        .map_err(auth_store::to_app_error)?
        .ok_or_else(|| AppError::auth_required("未登录").with_hint("运行 hust auth login"))
}

/// 一次需要 CAS 会话的命令执行上下文
pub(crate) struct Session {
    store: FileStore,
    saved_cookies: CookieJar,
    pub(crate) cookies: CookieJar,
    pub(crate) http: HttpClient,
}

impl Session {
    /// 加载会话并创建带 dump 目录的 HTTP 客户端
    pub(crate) fn open(dump_dir: Option<&Path>) -> Result<Self, AppError> {
        let store = open_store();
        let saved = require(&store)?;
        let http = HttpClient::with_dump_dir(dump_dir)?;
        Ok(Self {
            store,
            saved_cookies: saved.cookies.clone(),
            cookies: saved.cookies,
            http,
        })
    }

    /// 会话 Cookie 有变化时回写；已保存的用户信息保持不变
    pub(crate) fn finish(self) -> Result<(), AppError> {
        if self.cookies != self.saved_cookies {
            cas_session::update_cookies(&self.store, &self.cookies)
                .map_err(auth_store::to_app_error)?;
        }
        Ok(())
    }
}
