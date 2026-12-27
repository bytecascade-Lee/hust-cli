//! balance 命令处理

pub mod electricity;

use std::path::Path;

use rust_decimal::RoundingStrategy;

use crate::app::open_store;
use crate::auth::{session, store};
use crate::cli::balance::{BalanceArgs, BalanceCommand};
use crate::config::{self, app_paths};
use crate::error::AppError;
use crate::interact::Prompt;
use crate::output::{Card, Table, Type};
use crate::providers::one::{self, Balance};
use crate::providers::sdhq::{self, ElectricityData};
use crate::state::http::HttpClient;

pub fn not_configured_error() -> AppError {
    AppError::config("尚未配置电费房间").with_hint(
        "运行 hust balance electricity list 查看可选房间，再运行 hust balance electricity config --area ID --building ID --floor N --room ID 保存配置",
    )
}

fn electricity_human_value(data: &ElectricityData) -> String {
    match data.base_price {
        Some(base_price) => {
            let remaining = (data.remain_power * base_price)
                .round_dp_with_strategy(2, RoundingStrategy::MidpointAwayFromZero);
            format!("￥{remaining}")
        }
        None => format!("{} {}", data.remain_power, data.unit),
    }
}

fn build_balance_table(balance: &Balance, electricity: Option<&ElectricityData>) -> Table {
    let mut table = Table::new("余额", ["类型", "余额"])
        .row(["校园卡".to_owned(), format!("￥{}", balance.school_card)])
        .row(["网费".to_owned(), format!("￥{}", balance.internet_fees)]);
    table = match electricity {
        Some(data) => table.row_with_display(
            [
                "电费".to_owned(),
                format!("{} {}", data.remain_power, data.unit),
            ],
            ["电费".to_owned(), electricity_human_value(data)],
        ),
        None => table.row(["电费".to_owned(), "未配置".to_owned()]),
    };
    table
}

pub async fn run<P: Prompt>(
    args: BalanceArgs,
    dump_dir: Option<&Path>,
    prompt: &mut P,
) -> Result<Type, AppError> {
    let credential_store = open_store();

    let Some(saved) = session::load(&credential_store).map_err(store::to_app_error)? else {
        return Err(AppError::auth_required("未登录").with_hint("运行 hust auth login"));
    };
    let original_cookies = saved.cookies.clone();
    let mut jar = saved.cookies;
    let client = HttpClient::with_dump_dir(dump_dir)?;

    let output: Type = match args.command {
        None => {
            let electricity_config = config::load_config(app_paths::config_dir())?
                .balance
                .electricity;
            let fetched = one::fetch_balance(&client, &mut jar).await?;
            let electricity_data = match &electricity_config {
                Some(config) => {
                    let mut site = sdhq::site(&client, &mut jar);
                    Some(sdhq::get_electricity_balance(&mut site, &config.meter_id).await?)
                }
                None => None,
            };
            build_balance_table(&fetched.balance, electricity_data.as_ref()).into()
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
            electricity::run(&client, &mut jar, electricity_args, prompt).await?
        }
    };

    if jar != original_cookies {
        session::update_cookies(&credential_store, &jar).map_err(store::to_app_error)?;
    }

    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;

    use jiff::civil::DateTime;
    use rust_decimal::Decimal;

    use crate::common::amount::Amount;
    use crate::output::{Render, Theme};

    fn balance() -> Balance {
        Balance {
            school_card: Amount::from_str("88.50").expect("金额"),
            internet_fees: Amount::from_str("20.00").expect("金额"),
        }
    }

    fn electricity(remain_power: &str, base_price: Option<&str>) -> ElectricityData {
        ElectricityData {
            remain_power: Decimal::from_str(remain_power).expect("电量"),
            unit: "度".to_owned(),
            state: "在线".to_owned(),
            read_time: DateTime::ZERO,
            base_price: base_price.map(|price| Decimal::from_str(price).expect("电价")),
        }
    }

    #[test]
    fn electricity_human_value_uses_remaining_cost() {
        let data = electricity("82.90", Some("0.5800"));
        assert_eq!(electricity_human_value(&data), "￥48.08");
    }

    #[test]
    fn electricity_human_value_falls_back_to_power_without_price() {
        let data = electricity("82.90", None);
        assert_eq!(electricity_human_value(&data), "82.90 度");
    }

    #[test]
    fn balance_table_shows_remaining_cost_but_keeps_json_energy() {
        let data = electricity("82.90", Some("0.5800"));
        let table = build_balance_table(&balance(), Some(&data));
        let human = table.human(&Theme::NoColor, 120);
        assert!(human.contains("￥48.08"), "human: {human}");
        assert!(!human.contains("82.90 度"), "human: {human}");

        let json = table.json();
        assert_eq!(json["rows"][2][0], "电费");
        assert_eq!(json["rows"][2][1], "82.90 度");
    }

    #[test]
    fn balance_table_marks_unconfigured_electricity() {
        let table = build_balance_table(&balance(), None);
        let human = table.human(&Theme::NoColor, 120);
        assert!(human.contains("校园卡"), "human: {human}");
        assert!(human.contains("￥88.50"), "human: {human}");
        assert!(human.contains("网费"), "human: {human}");
        assert!(human.contains("￥20.00"), "human: {human}");
        assert!(human.contains("电费"), "human: {human}");
        assert!(human.contains("未配置"), "human: {human}");
        assert!(
            !human.contains("hust balance electricity"),
            "human: {human}"
        );
    }
}
