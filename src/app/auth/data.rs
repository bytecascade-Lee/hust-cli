//! auth 命令的响应数据与卡片输出

use std::path::PathBuf;

use jiff::Timestamp;
use uuid::Uuid;

use crate::auth::one::UserInfo;
use crate::common::time::ISO8601;
use crate::output::Card;

/// 登录结果
#[derive(Debug, Clone)]
pub struct LoginData {
    pub expired_at: Option<Timestamp>,
    pub user_info: Option<UserInfo>,
}

/// 二维码图片生成结果
#[derive(Debug, Clone)]
pub struct QrSaveData {
    pub uuid: Uuid,
    pub path: PathBuf,
    pub expired_at: Timestamp,
}

/// 会话状态
#[derive(Debug, Clone)]
pub struct StatusData {
    pub expired_at: Option<Timestamp>,
    pub user_info: Option<UserInfo>,
}

fn append_expired(card: Card, expired_at: Option<&Timestamp>) -> Card {
    match expired_at {
        Some(expired_at) => card.entry("会话过期时间", ISO8601(expired_at).to_string()),
        None => card.entry("会话有效期", "无过期时间"),
    }
}

fn append_user_info(card: Card, user_info: Option<&UserInfo>) -> Card {
    let Some(info) = user_info else {
        return card;
    };
    let fields = [
        ("姓名", info.name.as_deref()),
        ("学工号", info.id_number.as_deref()),
        ("院系", info.unit.as_deref()),
    ];
    let mut card = card;
    for (label, value) in fields {
        if let Some(value) = value.filter(|value| !value.is_empty()) {
            card.push_entry(label, value);
        }
    }
    card
}

fn append_contact_info(card: Card, user_info: Option<&UserInfo>) -> Card {
    let Some(info) = user_info else {
        return card;
    };
    let fields = [
        ("邮箱", info.email.as_deref()),
        ("手机", info.mobile.as_deref()),
    ];
    let mut card = card;
    for (label, value) in fields {
        if let Some(value) = value.filter(|value| !value.is_empty()) {
            card.push_entry(label, value);
        }
    }
    card
}

impl LoginData {
    pub fn into_card(self) -> Card {
        let card = Card::new("登录成功").subtitle("已登录");
        let card = append_user_info(card, self.user_info.as_ref());
        let card = append_expired(card, self.expired_at.as_ref());
        append_contact_info(card, self.user_info.as_ref())
    }
}

impl QrSaveData {
    pub fn into_card(self) -> Card {
        let uuid = self.uuid.to_string();
        Card::new("二维码信息")
            .subtitle("等待扫码")
            .entry("UUID", uuid.clone())
            .entry("二维码图片", self.path.display().to_string())
            .entry("过期时间", ISO8601(&self.expired_at).to_string())
            .entry("下一步", format!("hust auth qr --uuid {uuid}"))
    }
}

impl StatusData {
    pub fn into_card(self) -> Card {
        let card = Card::new("会话信息").subtitle("已登录");
        let card = append_user_info(card, self.user_info.as_ref());
        let card = append_expired(card, self.expired_at.as_ref());
        append_contact_info(card, self.user_info.as_ref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn status_card_orders_entries_and_hides_profile_fields() {
        let user_info = UserInfo {
            name: Some("张三".to_owned()),
            id_number: Some("U000000001".to_owned()),
            identity: Some("本科生".to_owned()),
            unit: Some("示例学院".to_owned()),
            sex: Some("男".to_owned()),
            email: Some("user@example.com".to_owned()),
            mobile: None,
        };
        let status = StatusData {
            expired_at: Some("2026-12-30T11:30:50Z".parse::<Timestamp>().expect("时间")),
            user_info: Some(user_info),
        };
        let card = status.into_card();
        let labels: Vec<_> = card
            .entries
            .iter()
            .map(|(label, _)| label.as_str())
            .collect();
        assert_eq!(labels, ["姓名", "学工号", "院系", "会话过期时间", "邮箱"]);
    }
}
