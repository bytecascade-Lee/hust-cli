//! auth 命令的响应数据与卡片输出

use jiff::Timestamp;
use serde::Serialize;
use uuid::Uuid;

use crate::auth::one::UserInfo;
use crate::common::time::{ISO8601, optional_timestamp_iso8601, timestamp_iso8601};
use crate::output::{Card, Hint, HintLevel, Type};

/// 用户基本信息
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SessionUserData {
    pub name: Option<String>,
    pub id_number: Option<String>,
    pub identity: Option<String>,
    pub unit: Option<String>,
    pub sex: Option<String>,
    pub email: Option<String>,
    pub mobile: Option<String>,
}

impl From<&UserInfo> for SessionUserData {
    fn from(info: &UserInfo) -> Self {
        Self {
            name: info.name.clone(),
            id_number: info.id_number.clone(),
            identity: info.identity.clone(),
            unit: info.unit.clone(),
            sex: info.sex.clone(),
            email: info.email.clone(),
            mobile: info.mobile.clone(),
        }
    }
}

/// 登录成功或会话状态展示数据
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SessionInfoData {
    #[serde(with = "optional_timestamp_iso8601")]
    pub expired_at: Option<Timestamp>,
    pub user: Option<SessionUserData>,
}

/// 二维码图片生成结果
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct QrSaveData {
    pub uuid: Uuid,
    pub path: String,
    #[serde(with = "timestamp_iso8601")]
    pub expired_at: Timestamp,
}

/// 退出登录结果
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LogoutData {
    pub logged_out: bool,
}

fn append_expired(card: Card, expired_at: Option<&Timestamp>) -> Card {
    match expired_at {
        Some(expired_at) => card.entry("会话过期时间", ISO8601(expired_at).to_string()),
        None => card.entry("会话有效期", "无过期时间"),
    }
}

fn append_user_info(card: Card, user: Option<&SessionUserData>) -> Card {
    let Some(info) = user else {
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

fn append_contact_info(card: Card, user: Option<&SessionUserData>) -> Card {
    let Some(info) = user else {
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

impl SessionInfoData {
    pub fn into_card(&self, title: &str, subtitle: &str) -> Type {
        let card = Card::new(title).subtitle(subtitle);
        let card = append_user_info(card, self.user.as_ref());
        let card = append_expired(card, self.expired_at.as_ref());
        append_contact_info(card, self.user.as_ref()).into()
    }
}

impl From<&SessionInfoData> for Type {
    fn from(data: &SessionInfoData) -> Self {
        data.into_card("会话信息", "已登录")
    }
}

impl From<&QrSaveData> for Type {
    fn from(data: &QrSaveData) -> Self {
        let uuid = data.uuid.to_string();
        Card::new("二维码信息")
            .subtitle("等待扫码")
            .entry("UUID", uuid.clone())
            .entry("二维码图片", data.path.clone())
            .entry("过期时间", ISO8601(&data.expired_at).to_string())
            .entry("下一步", format!("hust auth qr --uuid {uuid}"))
            .into()
    }
}

impl From<&LogoutData> for Type {
    fn from(_data: &LogoutData) -> Self {
        Hint::new(HintLevel::Success, "已退出登录。").into()
    }
}

impl QrSaveData {
    pub fn into_card(&self) -> Type {
        self.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::output::{Output, Render, Theme};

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
        let status = SessionInfoData {
            expired_at: Some("2001-12-30T00:00:00Z".parse::<Timestamp>().expect("时间")),
            user: Some(SessionUserData::from(&user_info)),
        };
        let card = status.into_card("会话信息", "已登录");
        let Type::Card(card) = card else {
            panic!("应为卡片输出");
        };
        let labels: Vec<_> = card
            .entries
            .iter()
            .map(|(label, _)| label.as_str())
            .collect();
        assert_eq!(labels, ["姓名", "学工号", "院系", "会话过期时间", "邮箱"]);
    }

    #[test]
    fn session_json_is_semantic() {
        let user_info = UserInfo {
            name: Some("张三".to_owned()),
            id_number: Some("U000000001".to_owned()),
            identity: Some("本科生".to_owned()),
            unit: Some("示例学院".to_owned()),
            sex: Some("男".to_owned()),
            email: None,
            mobile: None,
        };
        let status = SessionInfoData {
            expired_at: Some("2001-12-30T00:00:00Z".parse::<Timestamp>().expect("时间")),
            user: Some(SessionUserData::from(&user_info)),
        };
        let output = Output::new(&status, &status).expect("构造输出");
        assert_eq!(output.data()["expired_at"], "2001-12-30T00:00:00.000Z");
        assert_eq!(output.data()["user"]["name"], "张三");
        assert_eq!(output.data()["user"]["id_number"], "U000000001");
        assert!(output.data().get("entries").is_none());
        let human = output.human().human(&Theme::NoColor, 100);
        assert!(human.contains("会话信息"), "{human}");
        assert!(human.contains("张三"), "{human}");
    }

    #[test]
    fn logout_json_is_semantic() {
        let data = LogoutData { logged_out: true };
        let output = Output::new(&data, &data).expect("构造输出");
        assert_eq!(output.data()["logged_out"], true);
        let human = output.human().human(&Theme::NoColor, 80);
        assert!(human.contains("已退出登录"), "{human}");
    }
}
