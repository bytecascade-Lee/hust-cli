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
use crate::providers::hkwxy::{self, NetPlan};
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

fn net_usage_value(usage: &hkwxy::NetUsage) -> String {
    let mut parts = Vec::new();
    if let Some(used) = &usage.used {
        parts.push(format!("已用 {used}"));
    }
    match (&usage.remaining, &usage.total) {
        (Some(remaining), Some(total)) => {
            parts.push(format!("剩余 {remaining} / 共 {total}"));
        }
        (Some(remaining), None) => parts.push(format!("剩余 {remaining}")),
        (None, Some(total)) => parts.push(format!("共 {total}")),
        (None, None) => {}
    }
    parts.join("，")
}

fn build_net_card(plan: &NetPlan) -> Card {
    let mut card = Card::new("余额").subtitle("网费");
    if let Some(plan_name) = &plan.plan {
        card.push_entry("套餐", plan_name.clone());
    }
    if let Some(balance) = plan.balance {
        card.push_entry("余额", format!("{balance} 元"));
    }
    if let Some(expires_on) = plan.expires_on {
        card.push_entry("到期时间", expires_on.to_string());
    }
    for usage in &plan.usages {
        let value = net_usage_value(usage);
        if !value.is_empty() {
            card.push_entry(usage.name.clone(), value);
        }
    }
    card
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
            let mut site = hkwxy::site(&client, &mut jar);
            let plan = hkwxy::fetch_plan(&mut site).await?;
            build_net_card(&plan).into()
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

    fn net_traffic(value: &str) -> hkwxy::Traffic {
        hkwxy::Traffic::parse(value).expect("解析流量")
    }

    #[test]
    fn net_card_shows_plan_balance_expiry_and_usage() {
        let plan = NetPlan {
            plan: Some("流量计费套餐".to_owned()),
            balance: Some(Amount::from_str("0.01").expect("金额")),
            expires_on: Some(crate::common::time::parse_date("2001-12-31").expect("日期")),
            usages: vec![
                hkwxy::NetUsage {
                    name: "免费流量".to_owned(),
                    used: Some(net_traffic("17.56G")),
                    remaining: Some(net_traffic("2.44G")),
                    total: Some(net_traffic("20.00G")),
                },
                hkwxy::NetUsage {
                    name: "不限使用流量".to_owned(),
                    used: Some(net_traffic("0.00G")),
                    remaining: None,
                    total: None,
                },
            ],
        };
        let card = build_net_card(&plan);
        let human = card.human(&Theme::NoColor, 120);
        assert!(human.contains("余额 · 网费"), "human: {human}");
        assert!(human.contains("流量计费套餐"), "human: {human}");
        assert!(human.contains("0.01 元"), "human: {human}");
        assert!(human.contains("2001-12-31"), "human: {human}");
        assert!(human.contains("免费流量"), "human: {human}");
        assert!(
            human.contains("已用 17.56G，剩余 2.44G / 共 20.00G"),
            "human: {human}"
        );
        assert!(human.contains("不限使用流量"), "human: {human}");
        assert!(human.contains("已用 0.00G"), "human: {human}");

        let json = card.json();
        let entries = json["entries"].as_array().expect("条目数组");
        assert!(entries.iter().any(|entry| {
            entry["label"] == "免费流量" && entry["value"] == "已用 17.56G，剩余 2.44G / 共 20.00G"
        }));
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
