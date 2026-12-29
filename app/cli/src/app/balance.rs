//! balance 命令处理

mod data;
pub mod electricity;

use std::path::Path;

use crate::app::session::Session;
use crate::cli::balance::{BalanceArgs, BalanceCommand};
use crate::error::AppError;
use crate::interact::Prompt;
use crate::output::Output;
use crate::providers::hkwxy;
use crate::providers::one;
use crate::providers::sdhq;

pub fn not_configured_error() -> AppError {
    AppError::config("尚未配置电费房间").with_hint(
        "运行 hust balance electricity list 查看可选房间，再运行 hust balance electricity config --area ID --building ID --floor N --room ID 保存配置",
    )
}

pub async fn run<P: Prompt>(
    args: BalanceArgs,
    dump_dir: Option<&Path>,
    prompt: &mut P,
) -> Result<Output, AppError> {
    let mut session = Session::open(dump_dir)?;

    let output = match args.command {
        None => {
            let electricity_config = electricity::load_optional_electricity_config()?;
            let fetched = one::fetch_balance(&session.http, &mut session.cookies).await?;
            let electricity_data = match &electricity_config {
                Some(config) => {
                    let mut site = sdhq::site(&session.http, &mut session.cookies);
                    Some(sdhq::get_electricity_balance(&mut site, &config.meter_id).await?)
                }
                None => None,
            };
            let data = data::BalanceData::new(&fetched.balance, electricity_data.as_ref());
            Output::new(&data, &data)?
        }
        Some(BalanceCommand::Card) => {
            let fetched = one::fetch_balance(&session.http, &mut session.cookies).await?;
            let data = data::BalanceCardData::from(&fetched.balance);
            Output::new(&data, &data)?
        }
        Some(BalanceCommand::Net) => {
            let mut site = hkwxy::site(&session.http, &mut session.cookies);
            let plan = hkwxy::fetch_plan(&mut site).await?;
            let data = data::NetBalanceData::from(&plan);
            Output::new(&data, &data)?
        }
        Some(BalanceCommand::Electricity(electricity_args)) => {
            electricity::run(
                &session.http,
                &mut session.cookies,
                electricity_args,
                prompt,
            )
            .await?
        }
    };

    session.finish()?;
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;

    use jiff::civil::DateTime;
    use rust_decimal::Decimal;

    use crate::app::balance::data::{
        AreasData, BalanceCardData, BalanceData, NetBalanceData, NetUsageData, TrafficData,
    };
    use crate::common::amount::Amount;
    use crate::output::{Render, Theme};
    use crate::providers::hkwxy::NetPlan;
    use crate::providers::one::Balance;
    use crate::providers::sdhq::ElectricityData;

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
    fn balance_json_is_semantic_and_human_uses_remaining_cost() {
        let data = BalanceData::new(&balance(), Some(&electricity("82.90", Some("0.5800"))));
        let output = Output::new(&data, &data).expect("构造输出");

        assert_eq!(output.data()["school_card"], "88.50");
        assert_eq!(output.data()["internet_fees"], "20.00");
        assert_eq!(output.data()["electricity"]["remain_power"], "82.90");
        assert_eq!(output.data()["electricity"]["unit"], "度");
        assert_eq!(output.data()["electricity"]["base_price"], "0.5800");
        assert!(output.data().get("entries").is_none());

        let human = output.human().human(&Theme::NoColor, 120);
        assert!(human.contains("￥48.08"), "human: {human}");
        assert!(!human.contains("82.90 度"), "human: {human}");
    }

    #[test]
    fn balance_json_keeps_null_electricity_when_not_configured() {
        let data = BalanceData::new(&balance(), None);
        let output = Output::new(&data, &data).expect("构造输出");

        assert!(output.data()["electricity"].is_null());
        let human = output.human().human(&Theme::NoColor, 120);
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

    #[test]
    fn card_json_contains_only_business_fields() {
        let data = BalanceCardData::from(&balance());
        let output = Output::new(&data, &data).expect("构造输出");

        assert_eq!(output.data()["school_card"], "88.50");
        assert!(output.data().get("title").is_none());
        let human = output.human().human(&Theme::NoColor, 120);
        assert!(human.contains("88.50 元"), "human: {human}");
    }

    fn net_traffic(value: &str) -> hkwxy::Traffic {
        hkwxy::Traffic::parse(value).expect("解析流量")
    }

    fn net_usages() -> Vec<NetUsageData> {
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
        NetBalanceData::from(&plan).usages
    }

    #[test]
    fn net_json_is_semantic_and_human_shows_plan_usage() {
        let plan = NetPlan {
            plan: Some("流量计费套餐".to_owned()),
            balance: Some(Amount::from_str("0.01").expect("金额")),
            expires_on: Some(crate::common::time::parse_date("2001-12-31").expect("日期")),
            usages: Vec::new(),
        };
        let mut data = NetBalanceData::from(&plan);
        data.usages = net_usages();
        let output = Output::new(&data, &data).expect("构造输出");

        assert_eq!(output.data()["plan"], "流量计费套餐");
        assert_eq!(output.data()["balance"], "0.01");
        assert_eq!(output.data()["expires_on"], "2001-12-31");
        assert_eq!(output.data()["usages"][0]["name"], "免费流量");
        assert_eq!(output.data()["usages"][0]["used"]["value"], "17.56");
        assert_eq!(output.data()["usages"][0]["used"]["unit"], "G");
        assert_eq!(
            output.data()["usages"][1]["remaining"],
            serde_json::Value::Null
        );

        let human = output.human().human(&Theme::NoColor, 120);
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
    }

    #[test]
    fn traffic_data_displays_value_and_unit() {
        let traffic = TrafficData::from(&net_traffic("2.44G"));
        assert_eq!(traffic.to_string(), "2.44G");
    }

    #[test]
    fn empty_area_list_keeps_array_while_human_shows_hint() {
        let data = AreasData { areas: Vec::new() };
        let output = Output::new(&data, &data).expect("构造输出");

        assert_eq!(output.data()["areas"], serde_json::json!([]));
        let human = output.human().human(&Theme::NoColor, 120);
        assert!(human.contains("未查询到可用区域"), "human: {human}");
    }
}
