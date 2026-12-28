//! 集成测试站点登录 mock 辅助

use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

use super::fixtures::fixture;

/// 挂载 smartcourse CAS 登录跳转与会话 Cookie
pub async fn mount_smartcourse_login(server: &MockServer) {
    let base = server.uri();
    Mock::given(method("GET"))
        .and(path("/cas/login"))
        .respond_with(
            ResponseTemplate::new(302)
                .insert_header("Location", format!("{base}/fyportal-smartcourse/sso/hust")),
        )
        .mount(server)
        .await;
    Mock::given(method("GET"))
        .and(path("/fyportal-smartcourse/sso/hust"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header("Set-Cookie", "fanyamoocs=session-new; Path=/; HttpOnly")
                .set_body_string("<html><title>首页</title></html>"),
        )
        .mount(server)
        .await;
}

/// 挂载 mhub CAS 登录跳转与会话 Cookie
pub async fn mount_mhub_login(server: &MockServer, redirect_url: &str, session_cookie: &str) {
    let base = server.uri();
    Mock::given(method("GET"))
        .and(path("/cas/login"))
        .respond_with(ResponseTemplate::new(302).insert_header(
            "Location",
            format!("{base}/cas/landing?redirectUrl={redirect_url}"),
        ))
        .mount(server)
        .await;
    Mock::given(method("GET"))
        .and(path("/cas/landing"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header(
                    "Set-Cookie",
                    format!("JSESSIONID={session_cookie}; Path=/; HttpOnly"),
                )
                .set_body_string(fixture("common/landing.html")),
        )
        .mount(server)
        .await;
}

/// 挂载 hkwxy CAS 登录跳转与会话 Cookie
pub async fn mount_hkwxy_login(server: &MockServer) {
    let base = server.uri();
    Mock::given(method("GET"))
        .and(path("/cas/login"))
        .respond_with(
            ResponseTemplate::new(302)
                .insert_header("Location", format!("{base}/tp_up/v2?m=up&ticket=ST-1")),
        )
        .mount(server)
        .await;
    Mock::given(method("GET"))
        .and(path("/tp_up/v2"))
        .respond_with(
            ResponseTemplate::new(200)
                .insert_header(
                    "Set-Cookie",
                    "JSESSIONID=session-new; Path=/tp_up; HttpOnly",
                )
                .set_body_string("<html><title>智慧华中大</title></html>"),
        )
        .mount(server)
        .await;
}
