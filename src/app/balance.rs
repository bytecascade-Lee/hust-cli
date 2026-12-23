//! balance 命令处理

pub mod electricity;

use crate::app::open_store;
use crate::auth::{session, store};
use crate::cli::balance::{BalanceArgs, BalanceCommand};
use crate::config::{self, app_paths};
use crate::error::AppError;
use crate::output::{Card, Table, Type};
use crate::providers::one;
use crate::providers::sdhq;
use crate::state::http::HttpClient;

pub fn not_configured_error() -> AppError {
    AppError::config("尚未配置电费房间").with_hint(
        "运行 hust balance electricity list 查看可选房间，再运行 hust balance electricity config --area ID --building ID --floor N --room ID 保存配置",
    )
}

pub async fn run(args: BalanceArgs) -> Result<Type, AppError> {
    let credential_store = open_store();

    let Some(saved) = session::load(&credential_store).map_err(store::to_app_error)? else {
        return Err(AppError::auth_required("未登录").with_hint("运行 hust auth login"));
    };
    let original_cookies = saved.cookies.clone();
    let mut jar = saved.cookies;
    let client = HttpClient::new()?;

    let output: Type = match args.command {
        None => {
            let electricity_config = config::load_config(app_paths::config_dir())?
                .balance
                .electricity
                .ok_or_else(not_configured_error)?;
            let fetched = one::fetch_balance(&client, &mut jar).await?;
            let electricity_data =
                sdhq::get_electricity_balance(&client, &mut jar, &electricity_config.meter_id)
                    .await?;
            Table::new("余额", ["类型", "余额"])
                .row([
                    "校园卡".to_owned(),
                    format!("￥{}", fetched.balance.school_card),
                ])
                .row([
                    "网费".to_owned(),
                    format!("￥{}", fetched.balance.internet_fees),
                ])
                .row([
                    "电费".to_owned(),
                    format!(
                        "{} {}",
                        electricity_data.remain_power, electricity_data.unit
                    ),
                ])
                .into()
        }
        Some(BalanceCommand::Card) => {
            let fetched = one::fetch_balance(&client, &mut jar).await?;
            Card::new("余额")
                .subtitle("校园卡")
                .entry("金额", format!("{} 元", fetched.balance.school_card))
                .into()
        }
        Some(BalanceCommand::Net) => {
            let fetched = one::fetch_balance(&client, &mut jar).await?;
            Card::new("余额")
                .subtitle("网费")
                .entry("金额", format!("{} 元", fetched.balance.internet_fees))
                .into()
        }
        Some(BalanceCommand::Electricity(electricity_args)) => {
            electricity::run(&client, &mut jar, electricity_args).await?
        }
    };

    if jar != original_cookies {
        session::update_cookies(&credential_store, &jar).map_err(store::to_app_error)?;
    }

    Ok(output)
}
