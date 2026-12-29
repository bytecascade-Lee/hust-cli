//! HUSTPass CAS 协议：扫码登录与会话校验

use std::time::Duration;

use serde::Deserialize;
use url::Url;
use uuid::Uuid;

use crate::common::time;
use crate::error::AppError;
use crate::state::cookies::CookieJar;
use crate::state::http::HttpClient;

pub const CAS_LOGIN_URL: &str = "https://pass.hust.edu.cn/cas/login";
pub const QR_LOGIN_URL: &str = "https://pass.hust.edu.cn/cas/qyQrLogin";
pub const QR_CHECK_URL: &str = "https://pass.hust.edu.cn/cas/checkQRCodeScan";
pub const CAS_REDIRECT_HOST: &str = "one.hust.edu.cn";

pub const QR_POLL_INTERVAL: Duration = Duration::from_secs(3);
pub const QR_MAX_ATTEMPTS: u32 = 60;

#[derive(Debug, Deserialize)]
struct QrCheckResponse {
    #[serde(default)]
    redirect_url: Option<String>,
}

/// 二维码内容（CAS 要求 UUID 不带连字符）
pub fn qr_content(uuid: &Uuid) -> String {
    format!("{QR_LOGIN_URL}?uuid={}&service=", uuid.as_simple())
}

fn random_query_value() -> String {
    let nanos = time::now().as_nanosecond();
    format!("{:.15}", nanos as f64 / 1e15)
}

/// 解析轮询接口响应；空响应表示尚未扫码，非空 JSON 的 `redirect_url` 表示扫码完成
pub fn parse_qr_check_body(body: &[u8]) -> Result<Option<String>, AppError> {
    if body.iter().all(|b| b.is_ascii_whitespace()) {
        return Ok(None);
    }
    let parsed: QrCheckResponse = serde_json::from_slice(body)
        .map_err(|e| AppError::upstream(format!("二维码校验接口返回非 JSON 响应：{e}")))?;
    Ok(parsed.redirect_url.filter(|url| !url.is_empty()))
}

/// 轮询二维码扫描状态，返回后端给出的跳转地址
pub async fn poll_qr(
    client: &HttpClient,
    jar: &mut CookieJar,
    uuid: &Uuid,
    interval: Duration,
    max_attempts: u32,
) -> Result<String, AppError> {
    poll_qr_at(client, jar, QR_CHECK_URL, uuid, interval, max_attempts).await
}

pub async fn poll_qr_at(
    client: &HttpClient,
    jar: &mut CookieJar,
    check_url: &str,
    uuid: &Uuid,
    interval: Duration,
    max_attempts: u32,
) -> Result<String, AppError> {
    let headers = [
        ("X-Requested-With", "XMLHttpRequest"),
        ("Accept", "application/json, text/javascript, */*; q=0.01"),
        ("Referer", CAS_LOGIN_URL),
    ];
    let uuid = uuid.as_simple().to_string();

    for attempt in 1..=max_attempts {
        let random = random_query_value();
        let url = Url::parse_with_params(
            check_url,
            &[("random", random.as_str()), ("uuid", uuid.as_str())],
        )
        .map_err(|e| AppError::other(format!("构建二维码校验地址失败：{e}")))?;
        let response = client.get(&url, jar, &headers, false).await?;
        if !response.status.is_success() {
            return Err(AppError::upstream(format!(
                "二维码校验接口返回 HTTP {}",
                response.status.as_u16()
            )));
        }
        if let Some(redirect_url) = parse_qr_check_body(&response.body)? {
            return Ok(redirect_url);
        }
        if attempt < max_attempts {
            tokio::time::sleep(interval).await;
        }
    }

    Err(AppError::interactive("二维码扫描超时")
        .with_hint("运行 hust auth qr --save 重新生成二维码"))
}

/// 跟随扫码成功后的跳转地址，写入会话 Cookie
pub async fn complete_login(
    client: &HttpClient,
    jar: &mut CookieJar,
    redirect_url: &str,
) -> Result<(), AppError> {
    let url = Url::parse(redirect_url)
        .or_else(|_| Url::parse(CAS_LOGIN_URL).and_then(|base| base.join(redirect_url)))
        .map_err(|e| AppError::upstream(format!("二维码校验返回的跳转地址无效：{e}")))?;
    client.get(&url, jar, &[], true).await?;
    Ok(())
}

/// 检查当前 Cookie 是否构成有效的 CAS 会话
pub async fn check_login_status(
    client: &HttpClient,
    jar: &mut CookieJar,
) -> Result<bool, AppError> {
    check_login_status_at(client, jar, CAS_LOGIN_URL).await
}

pub async fn check_login_status_at(
    client: &HttpClient,
    jar: &mut CookieJar,
    login_url: &str,
) -> Result<bool, AppError> {
    let url =
        Url::parse(login_url).map_err(|e| AppError::other(format!("无效的 CAS 登录地址：{e}")))?;
    let response = client.get(&url, jar, &[], false).await?;
    Ok(is_logged_in_redirect(
        response.status.as_u16(),
        response.location(),
    ))
}

/// 302 跳转到 `one.hust.edu.cn` 即视为已登录
pub fn is_logged_in_redirect(status: u16, location: Option<&str>) -> bool {
    (300..400).contains(&status) && location.is_some_and(|loc| loc.contains(CAS_REDIRECT_HOST))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uuid_is_generated_and_formatted_without_hyphens() {
        let a = Uuid::new_v4();
        let b = Uuid::new_v4();
        assert_ne!(a, b);
        assert_eq!(a.as_simple().to_string().len(), 32);
    }

    #[test]
    fn builds_qr_payload() {
        let uuid = Uuid::parse_str("01234567-89ab-cdef-0123-456789abcdef").expect("解析 UUID");
        assert_eq!(
            qr_content(&uuid),
            "https://pass.hust.edu.cn/cas/qyQrLogin?uuid=0123456789abcdef0123456789abcdef&service="
        );
    }

    #[test]
    fn parses_qr_check_responses() {
        assert_eq!(parse_qr_check_body(b"").expect("空响应"), None);
        assert_eq!(parse_qr_check_body(b"  \n").expect("空白响应"), None);
        assert_eq!(
            parse_qr_check_body(br#"{"redirect_url":""}"#).expect("空跳转"),
            None
        );
        assert_eq!(
            parse_qr_check_body(br#"{"redirect_url":"https://one.hust.edu.cn/x"}"#)
                .expect("跳转地址"),
            Some("https://one.hust.edu.cn/x".to_owned())
        );
        let err = parse_qr_check_body(b"<html>oops</html>").expect_err("非 JSON");
        assert_eq!(err.kind(), crate::error::ErrorKind::Upstream);
    }

    #[test]
    fn recognizes_logged_in_redirect() {
        assert!(is_logged_in_redirect(
            302,
            Some("https://one.hust.edu.cn/portal")
        ));
        assert!(!is_logged_in_redirect(
            200,
            Some("https://one.hust.edu.cn/")
        ));
        assert!(!is_logged_in_redirect(
            302,
            Some("https://pass.hust.edu.cn/cas/login")
        ));
        assert!(!is_logged_in_redirect(302, None));
    }
}
