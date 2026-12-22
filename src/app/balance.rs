//! balance 命令处理

pub mod electricity;

use crate::app::open_store;
use crate::auth::{session, store};
use crate::cli::balance::{BalanceArgs, BalanceCommand};
use crate::config::{self, Config, CredentialStoreKind};
use crate::error::AppError;
use crate::providers::one::{self, Balance};
use crate::providers::sdhq;
use crate::state::http::HttpClient;

pub fn not_configured_error() -> AppError {
    AppError::config("尚未配置电费房间").with_hint(
        "运行 hust balance electricity list 查看可选房间，再运行 hust balance electricity config --area ID --building ID --floor N --room ID 保存配置",
    )
}

pub async fn run(
    store_kind: Option<CredentialStoreKind>,
    args: BalanceArgs,
) -> Result<String, AppError> {
    let config = Config::resolve(store_kind)?;
    let credential_store = open_store(&config)?;

    let Some(saved) = session::load(credential_store.as_ref()).map_err(store::to_app_error)? else {
        return Err(AppError::auth_required("未登录").with_hint("运行 hust auth login"));
    };
    let original_cookies = saved.cookies.clone();
    let mut jar = saved.cookies;
    let client = HttpClient::new()?;

    let output = match args.command {
        None => {
            let electricity_config = config::load_config(&config.config_dir)?
                .balance
                .electricity
                .ok_or_else(not_configured_error)?;
            let fetched = one::fetch_balance(&client, &mut jar).await?;
            let electricity_data =
                sdhq::get_electricity_balance(&client, &mut jar, &electricity_config.meter_id)
                    .await?;
            format_all(&fetched.balance, &electricity_data, &electricity_config)
        }
        Some(BalanceCommand::Card) => {
            let fetched = one::fetch_balance(&client, &mut jar).await?;
            format!("校园卡余额：{} 元", fetched.balance.school_card)
        }
        Some(BalanceCommand::Net) => {
            let fetched = one::fetch_balance(&client, &mut jar).await?;
            format!("网费余额：{} 元", fetched.balance.internet_fees)
        }
        Some(BalanceCommand::Electricity(electricity_args)) => {
            electricity::run(&client, &mut jar, &config, electricity_args).await?
        }
    };

    if jar != original_cookies {
        session::update_cookies(credential_store.as_ref(), &jar).map_err(store::to_app_error)?;
    }

    Ok(output)
}

fn format_all(
    balance: &Balance,
    electricity: &sdhq::ElectricityData,
    electricity_config: &config::electricity::ElectricityConfig,
) -> String {
    format!(
        "校园卡余额：{} 元\n网费余额：{} 元\n{}",
        balance.school_card,
        balance.internet_fees,
        electricity::format_electricity(electricity, electricity_config)
    )
}
