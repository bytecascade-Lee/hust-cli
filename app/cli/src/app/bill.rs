//! bill 命令处理

use std::path::Path;

use serde::Serialize;

use crate::app::format;
use crate::app::session::Session;
use crate::cli::bill::BillArgs;
use crate::common::amount::Amount;
use crate::error::AppError;
use crate::output::{Hint, HintLevel, Output, Table, Type};
use crate::providers::ecard::{self, Bill, BillPage};

/// 单条账单
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BillRecordData {
    pub summary: String,
    pub turnover_type: String,
    pub amount: Amount,
    pub balance: Option<Amount>,
    pub time: String,
    pub pay_name: Option<String>,
    pub consume_type: Option<String>,
    pub location: Option<String>,
    pub remark: Option<String>,
    pub order_id: Option<String>,
}

impl From<&Bill> for BillRecordData {
    fn from(bill: &Bill) -> Self {
        Self {
            summary: bill.summary.clone(),
            turnover_type: bill.turnover_type.clone(),
            amount: bill.amount,
            balance: bill.balance,
            time: bill.time.to_string(),
            pay_name: bill.pay_name.clone(),
            consume_type: bill.consume_type.clone(),
            location: bill.location.clone(),
            remark: bill.remark.clone(),
            order_id: bill.order_id.clone(),
        }
    }
}

/// 一页账单
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BillPageData {
    pub current: u32,
    pub size: u32,
    pub total: u32,
    pub pages: u32,
    pub records: Vec<BillRecordData>,
}

impl From<&BillPage> for BillPageData {
    fn from(page: &BillPage) -> Self {
        Self {
            current: page.current,
            size: page.size,
            total: page.total,
            pages: page.pages,
            records: page.records.iter().map(BillRecordData::from).collect(),
        }
    }
}

pub async fn run(args: BillArgs, dump_dir: Option<&Path>) -> Result<Output, AppError> {
    let mut session = Session::open(dump_dir)?;

    let page = {
        let mut site = ecard::site(&session.http, &mut session.cookies);
        ecard::fetch_page(&mut site, args.page, args.size).await?
    };

    session.finish()?;
    let data = BillPageData::from(&page);
    let human = data.into_type(args.full);
    Output::new(&data, human)
}

const DEFAULT_HEADERS: [&str; 5] = ["摘要", "类型", "金额", "余额", "时间"];
const FULL_HEADERS: [&str; 10] = [
    "摘要",
    "类型",
    "金额",
    "余额",
    "时间",
    "支付方式",
    "消费方式",
    "地点",
    "备注",
    "订单号",
];

fn bill_row(bill: &BillRecordData, full: bool) -> Vec<String> {
    let mut row = vec![
        bill.summary.clone(),
        bill.turnover_type.clone(),
        format!("￥{}", bill.amount),
        bill.balance
            .map_or_else(|| "-".to_owned(), |balance| format!("￥{balance}")),
        bill.time.replace('T', " "),
    ];
    if full {
        row.extend([
            format::text_or_dash(bill.pay_name.as_deref()),
            format::text_or_dash(bill.consume_type.as_deref()),
            format::text_or_dash(bill.location.as_deref()),
            format::text_or_dash(bill.remark.as_deref()),
            format::text_or_dash(bill.order_id.as_deref()),
        ]);
    }
    row
}

impl BillPageData {
    pub fn into_type(&self, full: bool) -> Type {
        if self.records.is_empty() {
            return Hint::new(HintLevel::Info, "本页没有账单记录。").into();
        }

        let title = if self.pages > 0 {
            format!(
                "校园卡账单 · 第 {} / {} 页 · 共 {} 条",
                self.current, self.pages, self.total
            )
        } else {
            "校园卡账单".to_owned()
        };

        let headers: &[&str] = if full {
            &FULL_HEADERS
        } else {
            &DEFAULT_HEADERS
        };
        let mut table = Table::new(title, headers.iter().copied()).index(1);
        for bill in &self.records {
            table.push_row(bill_row(bill, full));
        }
        table.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;

    use rust_decimal::Decimal;

    use crate::output::{Render, Theme};

    fn sample_page() -> BillPage {
        let time = crate::common::time::parse_datetime("2001-12-26 00:00:00").expect("时间");
        BillPage {
            current: 2,
            size: 2,
            total: 6,
            pages: 3,
            records: vec![
                Bill {
                    time,
                    turnover_type: "充值".to_owned(),
                    summary: "电子账户银行转账".to_owned(),
                    amount: Amount::new(Decimal::new(10000, 2)),
                    balance: Some(Amount::new(Decimal::new(12433, 2))),
                    pay_name: Some("电子账户银行转账".to_owned()),
                    consume_type: None,
                    location: None,
                    remark: None,
                    order_id: Some("ORDER-0001".to_owned()),
                },
                Bill {
                    time,
                    turnover_type: "消费".to_owned(),
                    summary: "示例食堂".to_owned(),
                    amount: Amount::new(Decimal::new(1000, 2)),
                    balance: Some(Amount::new(Decimal::new(2433, 2))),
                    pay_name: Some("电子账户消费".to_owned()),
                    consume_type: Some("手机NFC".to_owned()),
                    location: Some("1-101".to_owned()),
                    remark: Some("示例备注".to_owned()),
                    order_id: Some("ORDER-0002".to_owned()),
                },
            ],
        }
    }

    #[test]
    fn bill_json_is_semantic_and_human_contains_table() {
        let page = sample_page();
        let data = BillPageData::from(&page);
        let output = Output::new(&data, data.into_type(false)).expect("构造输出");

        assert_eq!(output.data()["current"], 2);
        assert_eq!(output.data()["size"], 2);
        assert_eq!(output.data()["total"], 6);
        assert_eq!(output.data()["pages"], 3);
        assert_eq!(output.data()["records"][0]["summary"], "电子账户银行转账");
        assert_eq!(output.data()["records"][0]["amount"], "100.00");
        assert_eq!(output.data()["records"][0]["balance"], "124.33");
        assert_eq!(output.data()["records"][0]["time"], "2001-12-26T00:00:00");
        assert!(output.data().get("headers").is_none());

        let human = output.human().human(&Theme::NoColor, 120);
        assert!(
            human.contains("校园卡账单 · 第 2 / 3 页 · 共 6 条"),
            "human: {human}"
        );
        assert!(human.contains("2001-12-26 00:00:00"), "human: {human}");
        assert!(human.contains("充值"), "human: {human}");
        assert!(human.contains("￥100.00"), "human: {human}");
        assert!(human.contains("￥124.33"), "human: {human}");
        assert!(human.contains("示例食堂"), "human: {human}");
    }

    #[test]
    fn full_bill_human_contains_extra_fields() {
        let data = BillPageData::from(&sample_page());
        let human = data.into_type(true).human(&Theme::NoColor, 220);
        assert!(human.contains("支付方式"), "{human}");
        assert!(human.contains("消费方式"), "{human}");
        assert!(human.contains("订单号"), "{human}");
        assert!(human.contains("手机NFC"), "{human}");
        assert!(human.contains("ORDER-0002"), "{human}");
    }

    #[test]
    fn empty_bill_keeps_array_and_shows_hint() {
        let page = BillPage {
            current: 1,
            size: 20,
            total: 0,
            pages: 0,
            records: Vec::new(),
        };
        let data = BillPageData::from(&page);
        let output = Output::new(&data, data.into_type(false)).expect("构造输出");
        assert_eq!(output.data()["records"], serde_json::json!([]));
        let human = output.human().human(&Theme::NoColor, 80);
        assert!(human.contains("没有账单"), "{human}");
    }

    #[test]
    fn amount_parsing_helpers_are_consistent() {
        assert_eq!(
            Amount::from_str("10.00").expect("金额"),
            Amount::new(Decimal::new(1000, 2))
        );
    }
}
