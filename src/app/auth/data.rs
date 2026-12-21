//! auth 命令的响应数据与文本输出

use std::fmt;
use std::path::PathBuf;

use jiff::Timestamp;
use uuid::Uuid;

use crate::auth::one::UserInfo;
use crate::auth::store::Backend;
use crate::common::time::ISO8601;

/// 登录结果
#[derive(Debug, Clone)]
pub struct LoginData {
    pub store: Backend,
    pub expired_at: Option<Timestamp>,
    pub user_info: Option<UserInfo>,
}

impl fmt::Display for LoginData {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        writeln!(f, "登录成功。")?;
        writeln!(f, "凭证存储：{}", self.store)?;
        match &self.expired_at {
            Some(expired_at) => writeln!(f, "会话过期时间：{}", ISO8601(expired_at))?,
            None => writeln!(f, "会话有效期：无过期时间")?,
        }
        if let Some(user_info) = &self.user_info {
            write!(f, "基本信息：\n{user_info}")?;
        }
        Ok(())
    }
}

/// 二维码图片生成结果
#[derive(Debug, Clone)]
pub struct QrSaveData {
    pub uuid: Uuid,
    pub path: PathBuf,
    pub expired_at: Timestamp,
}

impl fmt::Display for QrSaveData {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let uuid = self.uuid.to_string();
        writeln!(f, "UUID：{uuid}")?;
        writeln!(f, "二维码图片：{}", self.path.display())?;
        writeln!(f, "二维码过期时间：{}", ISO8601(&self.expired_at))?;
        writeln!(f, "使用企业微信扫码后，运行以下命令完成登录：")?;
        write!(f, "  hust auth qr --uuid {uuid}")
    }
}

/// 会话状态
#[derive(Debug, Clone)]
pub struct StatusData {
    pub expired_at: Option<Timestamp>,
    pub user_info: Option<UserInfo>,
}

impl fmt::Display for StatusData {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.expired_at {
            Some(expired_at) => write!(f, "已登录。\n会话过期时间：{}", ISO8601(expired_at))?,
            None => f.write_str("已登录。")?,
        }
        if let Some(user_info) = &self.user_info {
            write!(f, "\n基本信息：\n{user_info}")?;
        }
        Ok(())
    }
}
