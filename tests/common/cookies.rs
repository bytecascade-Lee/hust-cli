//! 集成测试 Cookie 构造辅助

use hust_cli_rs::state::cookies::{CookieJar, StoredCookie};

/// 向指定 URL 主机插入未过期的 Cookie
pub fn insert_cookie(jar: &mut CookieJar, base_url: &str, path: &str, name: &str, value: &str) {
    let domain = url::Url::parse(base_url)
        .expect("解析 mock 地址")
        .host_str()
        .expect("存在主机名")
        .to_owned();
    jar.insert_cookie(StoredCookie {
        domain,
        path: path.to_owned(),
        name: name.to_owned(),
        value: value.to_owned(),
        secure: false,
        http_only: true,
        expired_at: None,
    });
}
