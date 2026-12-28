//! 站点会话与请求公共层
//!
//! 负责站点基础配置、CAS 子系统登录、认证失效检测与重试一次，
//! 以及 JSON/文本请求的通用错误包装。各站点只保留业务路径与解析逻辑。

use reqwest::Method;
use serde::de::DeserializeOwned;
use url::Url;

use crate::auth::{
    ecard as ecard_auth, hkwxy as hkwxy_auth, hubs as hubs_auth, library as library_auth,
    mhub as mhub_auth, petyxy as petyxy_auth, register as register_auth, sdhq as sdhq_auth,
    smartcourse as smartcourse_auth,
};
use crate::error::AppError;
use crate::state::cookies::CookieJar;
use crate::state::http::{HttpClient, HttpResponse};

/// 站点认证方式
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum SiteAuth {
    /// 无需认证
    None,
    /// mhub CAS 子系统会话
    Mhub,
    /// 校园网门户 CAS 子系统会话
    Hkwxy,
    /// hubs CAS 子系统会话
    Hubs,
    /// sdhq CAS 子系统会话
    Sdhq,
    /// smartcourse CAS 子系统会话
    Smartcourse,
    /// ecard 校园卡系统 CAS 子系统令牌
    Ecard,
    /// 学校体育平台 CAS 子系统会话
    Petyxy,
    /// 学期注册系统 CAS 子系统会话
    Register,
    /// 图书馆 CAS 子系统会话
    Library,
}

/// HTML 响应是否可判定为登录失效页
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum HtmlAuth {
    /// 正常 HTML 响应不视为登录失效
    None,
    /// 首个非空白字符为 `<`
    Markup,
    /// 以 `<!doctype` 或 `<html` 开头
    Prefix,
    /// 包含指定登录页标记
    Contains(&'static [&'static str]),
}

/// 认证失效判定策略
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct AuthFailurePolicy {
    pub html: HtmlAuth,
    pub empty: bool,
}

impl AuthFailurePolicy {
    /// 不将 HTML 或空响应视为登录失效（仍检查 401/403/重定向）
    pub const HTML_NOT_AUTH: Self = Self {
        html: HtmlAuth::None,
        empty: false,
    };

    /// HTML 页面视为登录失效，空响应不单独判定
    pub const MARKUP: Self = Self {
        html: HtmlAuth::Markup,
        empty: false,
    };

    /// HTML 页面与空响应都视为登录失效
    pub const MARKUP_OR_EMPTY: Self = Self {
        html: HtmlAuth::Markup,
        empty: true,
    };
}

/// 动态请求头生成函数
pub(crate) type HeaderBuilder = fn(&SiteSpec, &CookieJar) -> Vec<(String, String)>;

/// 站点静态配置
#[derive(Debug, Clone)]
pub(crate) struct SiteSpec {
    pub name: &'static str,
    pub base_url: String,
    pub cas_login_url: String,
    pub auth: SiteAuth,
    pub auth_failure: AuthFailurePolicy,
    pub default_headers: Vec<(String, String)>,
    pub header_builder: Option<HeaderBuilder>,
    pub post_content_type: Option<String>,
}

impl SiteSpec {
    pub fn new(
        name: &'static str,
        base_url: impl Into<String>,
        cas_login_url: impl Into<String>,
        auth: SiteAuth,
        auth_failure: AuthFailurePolicy,
    ) -> Self {
        Self {
            name,
            base_url: base_url.into(),
            cas_login_url: cas_login_url.into(),
            auth,
            auth_failure,
            default_headers: Vec::new(),
            header_builder: None,
            post_content_type: None,
        }
    }

    /// 设置所有请求默认携带的请求头
    pub fn with_default_headers(
        mut self,
        headers: impl IntoIterator<Item = (impl Into<String>, impl Into<String>)>,
    ) -> Self {
        self.default_headers = headers
            .into_iter()
            .map(|(name, value)| (name.into(), value.into()))
            .collect();
        self
    }

    /// 设置按请求动态生成请求头的函数
    ///
    /// 每次发送请求时调用，适用于需要读取登录后 Cookie 的请求头。
    pub fn with_header_builder(mut self, builder: HeaderBuilder) -> Self {
        self.header_builder = Some(builder);
        self
    }

    /// 设置 POST 请求默认的 `Content-Type`
    pub fn with_post_content_type(mut self, content_type: impl Into<String>) -> Self {
        self.post_content_type = Some(content_type.into());
        self
    }
}

/// 站点会话请求客户端
///
/// 借用 `HttpClient` 与 `CookieJar`，负责在请求前补全子系统会话，
/// 认证失效时重新登录并重试一次。
pub struct SiteClient<'a> {
    http: &'a HttpClient,
    jar: &'a mut CookieJar,
    spec: SiteSpec,
}

impl<'a> SiteClient<'a> {
    pub(crate) fn new(http: &'a HttpClient, jar: &'a mut CookieJar, spec: SiteSpec) -> Self {
        Self { http, jar, spec }
    }

    pub(crate) fn base_url(&self) -> &str {
        self.spec.base_url.trim_end_matches('/')
    }

    pub(crate) fn referer(&self, path: &str) -> String {
        format!("{}{}", self.base_url(), path)
    }

    /// 发送 GET 请求并反序列化 JSON
    pub(crate) async fn get_json<T: DeserializeOwned>(
        &mut self,
        path: &str,
        query: &[(&str, &str)],
        headers: &[(&str, &str)],
    ) -> Result<T, AppError> {
        let policy = self.spec.auth_failure;
        self.get_json_with_policy(path, query, headers, policy)
            .await
    }

    /// 发送 GET 请求并反序列化 JSON，使用指定认证失效策略
    pub(crate) async fn get_json_with_policy<T: DeserializeOwned>(
        &mut self,
        path: &str,
        query: &[(&str, &str)],
        headers: &[(&str, &str)],
        policy: AuthFailurePolicy,
    ) -> Result<T, AppError> {
        self.request_json(Method::GET, path, query, None, headers, policy)
            .await
    }

    /// 发送 POST 请求并反序列化 JSON
    pub(crate) async fn post_json<T: DeserializeOwned>(
        &mut self,
        path: &str,
        body: &str,
        headers: &[(&str, &str)],
    ) -> Result<T, AppError> {
        let policy = self.spec.auth_failure;
        self.request_json(Method::POST, path, &[], Some(body), headers, policy)
            .await
    }

    /// 发送 GET 请求并读取 UTF-8 文本
    pub(crate) async fn get_text(
        &mut self,
        path: &str,
        query: &[(&str, &str)],
        headers: &[(&str, &str)],
    ) -> Result<String, AppError> {
        let policy = self.spec.auth_failure;
        self.get_text_with_policy(path, query, headers, policy)
            .await
    }

    /// 发送 GET 请求并读取 UTF-8 文本，使用指定认证失效策略
    pub(crate) async fn get_text_with_policy(
        &mut self,
        path: &str,
        query: &[(&str, &str)],
        headers: &[(&str, &str)],
        policy: AuthFailurePolicy,
    ) -> Result<String, AppError> {
        self.request_text(Method::GET, path, query, None, headers, policy)
            .await
    }

    /// 发送任意 GET/POST 请求并读取 UTF-8 文本
    pub(crate) async fn request_text(
        &mut self,
        method: Method,
        path: &str,
        query: &[(&str, &str)],
        body: Option<&str>,
        headers: &[(&str, &str)],
        policy: AuthFailurePolicy,
    ) -> Result<String, AppError> {
        let bytes = self
            .request_bytes(method, path, query, body, headers, policy)
            .await?;
        String::from_utf8(bytes).map_err(|e| {
            AppError::upstream(format!(
                "{} 接口 {path} 返回非 UTF-8 文本：{e}",
                self.spec.name
            ))
        })
    }

    async fn request_json<T: DeserializeOwned>(
        &mut self,
        method: Method,
        path: &str,
        query: &[(&str, &str)],
        body: Option<&str>,
        headers: &[(&str, &str)],
        policy: AuthFailurePolicy,
    ) -> Result<T, AppError> {
        let bytes = self
            .request_bytes(method, path, query, body, headers, policy)
            .await?;
        serde_json::from_slice(&bytes).map_err(|e| {
            AppError::upstream(format!(
                "{} 接口 {path} 返回非 JSON 响应：{e}",
                self.spec.name
            ))
        })
    }

    async fn request_bytes(
        &mut self,
        method: Method,
        path: &str,
        query: &[(&str, &str)],
        body: Option<&str>,
        headers: &[(&str, &str)],
        policy: AuthFailurePolicy,
    ) -> Result<Vec<u8>, AppError> {
        self.ensure_session().await?;

        let response = self.send_once(&method, path, query, body, headers).await?;
        if self.is_auth_failure(&response, policy) {
            self.login().await?;
            let retry = self.send_once(&method, path, query, body, headers).await?;
            if self.is_auth_failure(&retry, policy) {
                return Err(AppError::auth_required(format!(
                    "{} 登录已失效",
                    self.spec.name
                )));
            }
            return self.accept_response(retry, path);
        }

        self.accept_response(response, path)
    }

    fn accept_response(&self, response: HttpResponse, path: &str) -> Result<Vec<u8>, AppError> {
        if !response.status.is_success() {
            return Err(AppError::upstream(format!(
                "{} 接口 {path} 返回 HTTP {}",
                self.spec.name,
                response.status.as_u16()
            )));
        }
        Ok(response.body)
    }

    async fn ensure_session(&mut self) -> Result<(), AppError> {
        let base = self.base_url().to_owned();
        match self.spec.auth {
            SiteAuth::None => Ok(()),
            SiteAuth::Mhub => {
                if !mhub_auth::has_session_cookie(self.jar, &base) {
                    self.login().await?;
                }
                Ok(())
            }
            SiteAuth::Hkwxy => {
                if !hkwxy_auth::has_session_cookie(self.jar, &base) {
                    self.login().await?;
                }
                Ok(())
            }
            SiteAuth::Hubs => {
                if !hubs_auth::has_session_cookie(self.jar, &base) {
                    self.login().await?;
                }
                Ok(())
            }
            SiteAuth::Sdhq => {
                if !sdhq_auth::has_session_cookie(self.jar, &base) {
                    self.login().await?;
                }
                Ok(())
            }
            SiteAuth::Smartcourse => {
                if !smartcourse_auth::has_session_cookie(self.jar, &base) {
                    self.login().await?;
                }
                Ok(())
            }
            SiteAuth::Ecard => {
                if !ecard_auth::has_session_cookie(self.jar, &base) {
                    self.login().await?;
                }
                Ok(())
            }
            SiteAuth::Petyxy => {
                if !petyxy_auth::has_session_cookie(self.jar, &base) {
                    self.login().await?;
                }
                Ok(())
            }
            SiteAuth::Register => {
                if !register_auth::has_session_cookie(self.jar, &base) {
                    self.login().await?;
                }
                Ok(())
            }
            SiteAuth::Library => {
                if !library_auth::has_session_cookie(self.jar, &base) {
                    self.login().await?;
                }
                Ok(())
            }
        }
    }

    async fn login(&mut self) -> Result<(), AppError> {
        let base = self.base_url().to_owned();
        let cas_login_url = self.spec.cas_login_url.clone();
        let http = self.http;
        let jar = &mut *self.jar;
        match self.spec.auth {
            SiteAuth::None => Ok(()),
            SiteAuth::Mhub => mhub_auth::login_at(http, jar, &cas_login_url, &base).await,
            SiteAuth::Hkwxy => hkwxy_auth::login_at(http, jar, &cas_login_url, &base).await,
            SiteAuth::Hubs => hubs_auth::login_at(http, jar, &base).await,
            SiteAuth::Sdhq => sdhq_auth::login_at(http, jar, &cas_login_url, &base).await,
            SiteAuth::Smartcourse => {
                smartcourse_auth::login_at(http, jar, &cas_login_url, &base).await
            }
            SiteAuth::Ecard => ecard_auth::login_at(http, jar, &cas_login_url, &base).await,
            SiteAuth::Petyxy => petyxy_auth::login_at(http, jar, &cas_login_url, &base).await,
            SiteAuth::Register => register_auth::login_at(http, jar, &cas_login_url, &base).await,
            SiteAuth::Library => library_auth::login_at(http, jar, &cas_login_url, &base).await,
        }
    }

    async fn send_once(
        &mut self,
        method: &Method,
        path: &str,
        query: &[(&str, &str)],
        body: Option<&str>,
        headers: &[(&str, &str)],
    ) -> Result<HttpResponse, AppError> {
        let url = self.build_url(path, query)?;
        let dynamic_headers = self
            .spec
            .header_builder
            .map(|builder| builder(&self.spec, self.jar));
        let mut merged: Vec<(&str, &str)> = Vec::new();
        if let Some(dynamic) = dynamic_headers.as_ref() {
            for (name, value) in dynamic {
                merged.push((name.as_str(), value.as_str()));
            }
        } else {
            for (name, value) in &self.spec.default_headers {
                merged.push((name.as_str(), value.as_str()));
            }
        }
        if *method == Method::POST
            && let Some(content_type) = self.spec.post_content_type.as_deref()
        {
            merged.push(("Content-Type", content_type));
        }
        merged.extend_from_slice(headers);

        let http = self.http;
        let jar = &mut *self.jar;
        if *method == Method::POST {
            http.post(&url, jar, &merged, body.unwrap_or(""), false)
                .await
        } else {
            http.get(&url, jar, &merged, false).await
        }
    }

    fn build_url(&self, path: &str, query: &[(&str, &str)]) -> Result<Url, AppError> {
        let base = self.base_url();
        let mut url = Url::parse(&format!("{base}{path}"))
            .map_err(|e| AppError::other(format!("无效的 {} 请求地址：{e}", self.spec.name)))?;
        if !query.is_empty() {
            url.query_pairs_mut().extend_pairs(query);
        }
        Ok(url)
    }

    fn is_auth_failure(&self, response: &HttpResponse, policy: AuthFailurePolicy) -> bool {
        if matches!(self.spec.auth, SiteAuth::None) {
            return false;
        }
        if matches!(response.status.as_u16(), 401 | 403) || response.status.is_redirection() {
            return true;
        }
        if policy.empty && response.body.is_empty() {
            return true;
        }
        match policy.html {
            HtmlAuth::None => false,
            HtmlAuth::Markup => looks_like_markup(&response.body),
            HtmlAuth::Prefix => looks_like_html_prefix(&response.body),
            HtmlAuth::Contains(patterns) => {
                let text = String::from_utf8_lossy(&response.body);
                patterns.iter().any(|pattern| text.contains(pattern))
            }
        }
    }
}

fn looks_like_markup(body: &[u8]) -> bool {
    body.iter()
        .find(|byte| !byte.is_ascii_whitespace())
        .is_some_and(|byte| *byte == b'<')
}

fn looks_like_html_prefix(body: &[u8]) -> bool {
    let prefix = body
        .iter()
        .copied()
        .skip_while(u8::is_ascii_whitespace)
        .take(32)
        .collect::<Vec<_>>();
    let text = String::from_utf8_lossy(&prefix).to_ascii_lowercase();
    text.starts_with("<!doctype") || text.starts_with("<html")
}
