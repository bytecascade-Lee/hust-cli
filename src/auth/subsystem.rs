//! 通用 CAS 子系统登录流程：清理旧会话、跟随重定向并校验新会话

use url::Url;

use crate::error::AppError;
use crate::state::cookies::CookieJar;
use crate::state::http::HttpClient;

/// 登录前旧 Cookie 的清理范围
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ClearScope {
    /// 不清理
    None,
    /// 清理目标主机上的指定 Cookie
    Host,
    /// 清理所有主机上的指定 Cookie
    AllHosts,
}

/// 登录响应状态码的判定策略
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum LoginStatus {
    /// 不检查状态码
    Any,
    /// 仅 2xx 视为成功
    Success,
    /// 2xx 与 3xx 均视为成功
    SuccessOrRedirect,
}

/// 一次 CAS 子系统登录的参数
pub(crate) struct CasLoginSpec<'a> {
    /// 用于错误信息的站点名称，例如“图书馆”“smartcourse 子系统”
    pub display_name: &'a str,
    pub base_url: &'a str,
    pub cas_login_url: &'a str,
    /// 判定已登录所需的 Cookie 名称（任一存在即可）
    pub session_cookies: &'a [&'a str],
    /// 登录前清理的旧 Cookie 名称
    pub clear_cookies: &'a [&'a str],
    pub clear_scope: ClearScope,
    pub status: LoginStatus,
}

/// 通过 CAS 建立子系统会话
pub(crate) async fn login_redirecting(
    client: &HttpClient,
    jar: &mut CookieJar,
    spec: CasLoginSpec<'_>,
) -> Result<(), AppError> {
    let url = Url::parse(spec.cas_login_url)
        .map_err(|e| AppError::other(format!("无效的 CAS 子系统登录地址：{e}")))?;

    match spec.clear_scope {
        ClearScope::None => {}
        ClearScope::Host => jar.remove_for_url(spec.base_url, spec.clear_cookies),
        ClearScope::AllHosts => jar.remove_by_names(spec.clear_cookies),
    }

    let response = client.get(&url, jar, &[], true).await?;
    let invalid_status = match spec.status {
        LoginStatus::Any => false,
        LoginStatus::Success => !response.status.is_success(),
        LoginStatus::SuccessOrRedirect => {
            !response.status.is_success() && !response.status.is_redirection()
        }
    };
    if invalid_status {
        return Err(AppError::upstream(format!(
            "{}登录返回 HTTP {}",
            spec.display_name,
            response.status.as_u16()
        )));
    }

    let logged_in = spec
        .session_cookies
        .iter()
        .any(|name| jar.find_unexpired_for_url(spec.base_url, name).is_some());
    if !logged_in {
        return Err(AppError::auth_required(format!(
            "{}登录失败，CAS 会话可能已失效",
            spec.display_name
        ))
        .with_hint("运行 hust auth login"));
    }
    Ok(())
}
