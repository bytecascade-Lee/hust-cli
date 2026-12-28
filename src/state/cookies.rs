//! Cookie 容器：存储、匹配、过期判断

use jiff::{SignedDuration, Timestamp};
use serde::{Deserialize, Serialize};
use url::Url;

use crate::common::time::now;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StoredCookie {
    pub domain: String,
    pub path: String,
    pub name: String,
    pub value: String,

    #[serde(default)]
    pub secure: bool,

    #[serde(default)]
    pub http_only: bool,

    #[serde(with = "crate::common::time::optional_timestamp_iso8601")]
    pub expired_at: Option<Timestamp>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CookieJar {
    #[serde(default)]
    pub cookies: Vec<StoredCookie>,
}

impl CookieJar {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn ingest_set_cookie(&mut self, request_url: &Url, raw: &str) {
        self.ingest_set_cookie_at(request_url, raw, now());
    }

    pub fn ingest_set_cookie_at(&mut self, request_url: &Url, raw: &str, now: Timestamp) {
        let Ok(cookie) = cookie::Cookie::parse(raw) else {
            return;
        };
        let (name, value) = cookie.name_value();
        if name.is_empty() {
            return;
        }
        let Some(host) = request_url.host_str() else {
            return;
        };
        let host = host.to_ascii_lowercase();
        let domain = cookie
            .domain()
            .map(|d| d.trim_start_matches('.').trim().to_ascii_lowercase())
            .filter(|d| !d.is_empty())
            .unwrap_or_else(|| host.clone());
        if !domain_matches(&host, &domain) {
            return;
        }
        let path = cookie
            .path()
            .filter(|p| p.starts_with('/'))
            .map(str::to_owned)
            .unwrap_or_else(|| default_path(request_url.path()));

        let expired_at = if let Some(max_age) = cookie.max_age() {
            let seconds = max_age.whole_seconds();
            if seconds <= 0 {
                Some(now - SignedDuration::from_secs(1))
            } else {
                now.checked_add(SignedDuration::from_secs(seconds)).ok()
            }
        } else {
            cookie
                .expires_datetime()
                .and_then(|dt| Timestamp::from_second(dt.unix_timestamp()).ok())
        };

        self.cookies
            .retain(|c| !(c.domain == domain && c.path == path && c.name == name));
        if let Some(expiry) = expired_at
            && expiry <= now
        {
            return;
        }
        self.cookies.push(StoredCookie {
            domain,
            path,
            name: name.to_owned(),
            value: value.to_owned(),
            secure: cookie.secure().unwrap_or(false),
            http_only: cookie.http_only().unwrap_or(false),
            expired_at,
        });
    }

    /// 直接插入一个已构造好的 Cookie，同名同路径的旧 Cookie 会被替换
    pub fn insert_cookie(&mut self, cookie: StoredCookie) {
        self.cookies.retain(|c| {
            !(c.domain == cookie.domain && c.path == cookie.path && c.name == cookie.name)
        });
        self.cookies.push(cookie);
    }

    /// 指定主机是否存在任意未过期的 Cookie
    pub fn has_cookies_for_host(&self, host: &str) -> bool {
        let host = host.to_ascii_lowercase();
        let now = now();
        self.cookies.iter().any(|cookie| {
            domain_matches(&host, &cookie.domain)
                && cookie.expired_at.is_none_or(|expired_at| expired_at > now)
        })
    }

    /// 按名称查找适用于指定主机的未过期 Cookie
    pub fn find_unexpired(&self, host: &str, name: &str) -> Option<&StoredCookie> {
        let host = host.to_ascii_lowercase();
        let now = now();
        self.cookies.iter().find(|cookie| {
            cookie.name == name
                && domain_matches(&host, &cookie.domain)
                && cookie.expired_at.is_none_or(|expired_at| expired_at > now)
        })
    }

    /// 按名称查找适用于指定 URL 主机的未过期 Cookie
    pub fn find_unexpired_for_url(&self, base_url: &str, name: &str) -> Option<&StoredCookie> {
        let host = host_of_url(base_url)?;
        self.find_unexpired(&host, name)
    }

    /// 指定 URL 主机是否存在任意未过期的 Cookie
    pub fn has_cookies_for_url(&self, base_url: &str) -> bool {
        host_of_url(base_url).is_some_and(|host| self.has_cookies_for_host(&host))
    }

    /// 按名称删除指定主机上的 Cookie（包含已过期项）
    pub fn remove_for_host(&mut self, host: &str, names: &[&str]) {
        self.remove_for_host_with(host, |cookie| names.contains(&cookie.name.as_str()));
    }

    /// 删除指定主机上满足谓词的 Cookie
    pub fn remove_for_host_with(
        &mut self,
        host: &str,
        mut predicate: impl FnMut(&StoredCookie) -> bool,
    ) {
        self.cookies
            .retain(|cookie| !(domain_matches(host, &cookie.domain) && predicate(cookie)));
    }

    /// 按名称删除指定 URL 主机上的 Cookie
    pub fn remove_for_url(&mut self, base_url: &str, names: &[&str]) {
        if let Some(host) = host_of_url(base_url) {
            self.remove_for_host(&host, names);
        }
    }

    /// 按名称删除所有主机上的 Cookie
    pub fn remove_by_names(&mut self, names: &[&str]) {
        self.cookies
            .retain(|cookie| !names.contains(&cookie.name.as_str()));
    }

    pub fn header_for(&self, url: &Url) -> Option<String> {
        self.header_for_at(url, now())
    }

    pub fn header_for_at(&self, url: &Url, now: Timestamp) -> Option<String> {
        let host = url.host_str()?.to_ascii_lowercase();
        let scheme = url.scheme();
        let path = if url.path().is_empty() {
            "/"
        } else {
            url.path()
        };
        let mut matched: Vec<&StoredCookie> = self
            .cookies
            .iter()
            .filter(|c| c.expired_at.is_none_or(|e| e > now))
            .filter(|c| domain_matches(&host, &c.domain))
            .filter(|c| path_matches(path, &c.path))
            .filter(|c| !c.secure || scheme == "https")
            .collect();
        if matched.is_empty() {
            return None;
        }
        matched.sort_by(|a, b| {
            b.path
                .len()
                .cmp(&a.path.len())
                .then_with(|| a.name.cmp(&b.name))
        });
        let header = matched
            .iter()
            .map(|c| format!("{}={}", c.name, c.value))
            .collect::<Vec<_>>()
            .join("; ");
        Some(header)
    }

    pub fn remove_expired(&mut self, now: Timestamp) {
        self.cookies
            .retain(|c| c.expired_at.is_none_or(|e| e > now));
    }

    pub fn earliest_expiry(&self) -> Option<Timestamp> {
        self.cookies.iter().filter_map(|c| c.expired_at).min()
    }
}

/// 判断主机是否匹配 Cookie 域（忽略大小写与前导点，要求子域边界）
pub fn domain_matches(host: &str, domain: &str) -> bool {
    let host = host.to_ascii_lowercase();
    let domain = domain.trim_start_matches('.').to_ascii_lowercase();
    host == domain
        || (host.len() > domain.len()
            && host.ends_with(&domain)
            && host.as_bytes()[host.len() - domain.len() - 1] == b'.')
}

fn host_of_url(base_url: &str) -> Option<String> {
    Url::parse(base_url)
        .ok()?
        .host_str()
        .map(str::to_ascii_lowercase)
}

fn path_matches(request_path: &str, cookie_path: &str) -> bool {
    if request_path == cookie_path {
        return true;
    }
    if !request_path.starts_with(cookie_path) {
        return false;
    }
    cookie_path.ends_with('/') || request_path.as_bytes().get(cookie_path.len()) == Some(&b'/')
}

fn default_path(request_path: &str) -> String {
    if request_path.is_empty() || !request_path.starts_with('/') {
        return "/".to_owned();
    }
    match request_path.rfind('/') {
        Some(0) | None => "/".to_owned(),
        Some(idx) => request_path[..idx].to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(raw: &str) -> Url {
        Url::parse(raw).expect("解析 URL")
    }

    fn ts(seconds: i64) -> Timestamp {
        Timestamp::from_second(seconds).expect("构造时间戳")
    }

    #[test]
    fn harvests_cookie_and_sends_it_to_matching_hosts() {
        let mut jar = CookieJar::new();
        let cas = url("https://pass.hust.edu.cn/cas/qyQrLogin?uuid=x");
        jar.ingest_set_cookie_at(&cas, "TGC=abc123; Path=/; HttpOnly", ts(1_000));

        assert_eq!(
            jar.header_for_at(&url("https://pass.hust.edu.cn/cas/login"), ts(1_001)),
            Some("TGC=abc123".to_owned())
        );
        assert_eq!(
            jar.header_for_at(&url("https://mhub.hust.edu.cn/"), ts(1_001)),
            None
        );
    }

    #[test]
    fn domain_attribute_matches_subdomains_only() {
        let mut jar = CookieJar::new();
        jar.ingest_set_cookie_at(
            &url("https://pass.hust.edu.cn/cas/login"),
            "SSO=1; Domain=.hust.edu.cn; Path=/",
            ts(1_000),
        );

        assert_eq!(
            jar.header_for_at(&url("https://one.hust.edu.cn/"), ts(1_001)),
            Some("SSO=1".to_owned())
        );
        assert_eq!(
            jar.header_for_at(&url("https://evil-hust.edu.cn/"), ts(1_001)),
            None
        );
        assert_eq!(
            jar.header_for_at(&url("https://hust.edu.cn.evil.com/"), ts(1_001)),
            None
        );
    }

    #[test]
    fn path_matching_requires_segment_boundary() {
        let mut jar = CookieJar::new();
        jar.ingest_set_cookie_at(
            &url("https://pass.hust.edu.cn/cas/login"),
            "CAS=1",
            ts(1_000),
        );
        // 默认路径为 /cas
        assert_eq!(
            jar.header_for_at(&url("https://pass.hust.edu.cn/cas/login"), ts(1_001)),
            Some("CAS=1".to_owned())
        );
        assert_eq!(
            jar.header_for_at(&url("https://pass.hust.edu.cn/casfoo"), ts(1_001)),
            None
        );
    }

    #[test]
    fn secure_cookies_are_only_sent_over_https() {
        let mut jar = CookieJar::new();
        jar.ingest_set_cookie_at(
            &url("https://pass.hust.edu.cn/cas/login"),
            "TGC=1; Secure; Path=/",
            ts(1_000),
        );
        assert_eq!(
            jar.header_for_at(&url("http://pass.hust.edu.cn/cas/login"), ts(1_001)),
            None
        );
        assert!(
            jar.header_for_at(&url("https://pass.hust.edu.cn/cas/login"), ts(1_001))
                .is_some()
        );
    }

    #[test]
    fn expiry_and_max_age_override_existing_cookie() {
        let mut jar = CookieJar::new();
        let cas = url("https://pass.hust.edu.cn/cas/login");
        let base = ts(1_700_000_000);
        jar.ingest_set_cookie_at(&cas, "TGC=old; Path=/; Max-Age=100", base);
        assert!(
            jar.header_for_at(
                &url("https://pass.hust.edu.cn/x"),
                base + SignedDuration::from_secs(50)
            )
            .is_some()
        );
        assert!(
            jar.header_for_at(
                &url("https://pass.hust.edu.cn/x"),
                base + SignedDuration::from_secs(101)
            )
            .is_none()
        );

        jar.ingest_set_cookie_at(
            &cas,
            "TGC=new; Path=/; Expires=Mon, 01 Jan 2001 00:00:00 GMT",
            base,
        );
        assert!(
            jar.header_for_at(&url("https://pass.hust.edu.cn/x"), base)
                .is_none()
        );
        assert!(jar.cookies.is_empty());
    }

    #[test]
    fn earliest_expiry_ignores_session_cookies() {
        let mut jar = CookieJar::new();
        let cas = url("https://pass.hust.edu.cn/cas/login");
        jar.ingest_set_cookie_at(&cas, "SESSION=1; Path=/", ts(1_000));
        assert_eq!(jar.earliest_expiry(), None);
        jar.ingest_set_cookie_at(&cas, "TGC=1; Path=/; Max-Age=60", ts(1_000));
        assert_eq!(jar.earliest_expiry(), Some(ts(1_060)));
    }

    #[test]
    fn ignores_cookie_for_foreign_domain() {
        let mut jar = CookieJar::new();
        jar.ingest_set_cookie_at(
            &url("https://pass.hust.edu.cn/cas/login"),
            "bad=1; Domain=evil.com; Path=/",
            ts(1_000),
        );
        assert!(jar.cookies.is_empty());
    }
}
