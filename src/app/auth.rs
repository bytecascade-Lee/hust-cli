//! auth 命令处理

pub mod data;

use jiff::Timestamp;
use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::time::Duration;
use uuid::Uuid;

use super::open_store;
use crate::auth::{cas, one, session, store};
use crate::cli::auth::{LoginArgs, QrArgs};
use crate::common::time;
use crate::config::app_paths;
use crate::error::AppError;
use crate::output::{Hint, HintLevel, Type};
use crate::state::cookies::CookieJar;
use crate::state::http::HttpClient;
use crate::util::qr;
use data::{LoginData, QrSaveData, StatusData};

const QR_LOGIN_TTL_SECONDS: Duration = Duration::from_secs(180);

fn qr_expired_at() -> Result<Timestamp, AppError> {
    time::now()
        .checked_add(QR_LOGIN_TTL_SECONDS)
        .map_err(|e| AppError::other(format!("计算二维码过期时间失败：{e}")))
}

fn default_qr_path(uuid: &Uuid) -> PathBuf {
    let short = &uuid.as_simple().to_string()[..8];
    app_paths::temp_dir().join(format!("hust-qr-{short}.png"))
}

pub async fn login(args: LoginArgs, dump_dir: Option<&Path>) -> Result<Type, AppError> {
    if !std::io::stderr().is_terminal() {
        return Err(
            AppError::interactive("无法在终端显示二维码：stderr 不是终端").with_hint(
                "使用 hust auth qr --save 生成二维码图片，再用 hust auth qr --uuid <UUID> 等待扫码",
            ),
        );
    }

    let credential_store = open_store();

    let uuid = Uuid::new_v4();
    let content = cas::qr_content(&uuid);
    let rendered = qr::render_for_terminal(&content, args.qr_format)?;
    eprintln!("{rendered}");
    eprintln!("请使用企业微信扫描上方二维码（UUID：{uuid}）。");
    eprintln!("正在等待扫码（最多 3 分钟）...");

    let data = wait_for_login(&uuid, &credential_store, dump_dir).await?;
    Ok(data.into_card().into())
}

pub async fn qr(args: QrArgs, dump_dir: Option<&Path>) -> Result<Type, AppError> {
    if let Some(uuid) = args.uuid {
        let credential_store = open_store();

        eprintln!("正在等待扫码（UUID：{uuid}）...");
        let data = wait_for_login(&uuid, &credential_store, dump_dir).await?;
        return Ok(data.into_card().into());
    }

    if args.save || args.out.is_some() {
        let uuid = Uuid::new_v4();
        let content = cas::qr_content(&uuid);
        let png = qr::render_png(&content)?;
        let path = args.out.unwrap_or_else(|| default_qr_path(&uuid));
        write_png(&path, &png)?;
        let absolute = std::path::absolute(&path).unwrap_or(path);
        let data = QrSaveData {
            uuid,
            path: absolute,
            expired_at: qr_expired_at()?,
        };
        return Ok(data.into_card().into());
    }

    Err(AppError::usage("需要指定 --save/--out 或 --uuid")
        .with_hint("步骤一：hust auth qr --save；步骤二：hust auth qr --uuid <UUID>"))
}

fn write_png(path: &PathBuf, png: &[u8]) -> Result<(), AppError> {
    if let Some(parent) = path.parent()
        && !parent.as_os_str().is_empty()
    {
        std::fs::create_dir_all(parent).map_err(|e| {
            AppError::config(format!("创建二维码输出目录 {} 失败：{e}", parent.display()))
        })?;
    }
    std::fs::write(path, png)
        .map_err(|e| AppError::config(format!("写入二维码图片 {} 失败：{e}", path.display())))
}

/// 等待扫码完成并保存会话
async fn wait_for_login(
    uuid: &Uuid,
    store: &dyn store::CredentialStore,
    dump_dir: Option<&Path>,
) -> Result<LoginData, AppError> {
    let client = HttpClient::with_dump_dir(dump_dir)?;
    let mut jar = CookieJar::new();
    let redirect_url = cas::poll_qr(
        &client,
        &mut jar,
        uuid,
        cas::QR_POLL_INTERVAL,
        cas::QR_MAX_ATTEMPTS,
    )
    .await?;

    cas::complete_login(&client, &mut jar, &redirect_url).await?;
    if !cas::check_login_status(&client, &mut jar).await? {
        return Err(AppError::auth_required("登录未产生有效的 CAS 会话")
            .with_hint("重新运行 hust auth login"));
    }

    let user_info = match one::fetch_my_info(&client, &mut jar).await {
        Ok(info) => Some(info),
        Err(err) => {
            tracing::warn!(error = %err, "获取用户信息失败");
            eprintln!("警告：获取用户信息失败：{err}");
            None
        }
    };

    let saved = session::save(store, &jar, user_info.clone()).map_err(store::to_app_error)?;
    tracing::info!(
        has_user_info = user_info.is_some(),
        "CAS 登录成功，会话已保存"
    );
    Ok(LoginData {
        expired_at: saved.expired_at(),
        user_info,
    })
}

pub async fn status(dump_dir: Option<&Path>) -> Result<Type, AppError> {
    let credential_store = open_store();

    let Some(saved) = session::load(&credential_store).map_err(store::to_app_error)? else {
        return Err(AppError::auth_required("未登录").with_hint("运行 hust auth login"));
    };

    let client = HttpClient::with_dump_dir(dump_dir)?;
    let mut jar = saved.cookies.clone();
    if !cas::check_login_status(&client, &mut jar).await? {
        return Err(
            AppError::auth_required("CAS 会话已过期或无效").with_hint("运行 hust auth login")
        );
    }

    tracing::debug!("CAS 会话校验通过");
    let data = StatusData {
        expired_at: saved.expired_at(),
        user_info: saved.user_info,
    };
    Ok(data.into_card().into())
}

pub async fn logout() -> Result<Type, AppError> {
    let credential_store = open_store();
    session::clear(&credential_store).map_err(store::to_app_error)?;
    tracing::info!("已清除本地会话");
    Ok(Hint::new(HintLevel::Success, "已退出登录。").into())
}
