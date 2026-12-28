//! bill 命令处理

use std::path::Path;

use jiff::civil::DateTime;

use crate::app::open_store;
use crate::auth::{session, store};
use crate::cli::bill::BillArgs;
use crate::error::AppError;
use crate::output::{Hint, HintLevel, Table, Type};
use crate::providers::ecard::{self, Bill, BillPage};
use crate::state::http::HttpClient;

pub async fn run(args: BillArgs, dump_dir: Option<&Path>) -> Result<Type, AppError> {
    let credential_store = open_store();

    let Some(saved) = session::load(&credential_store).map_err(store::to_app_error)? else {
        return Err(AppError::auth_required("未登录").with_hint("运行 hust auth login"));
    };
    let original_cookies = saved.cookies.clone();
    let mut jar = saved.cookies;
    let client = HttpClient::with_dump_dir(dump_dir)?;

    let page = {
        let mut site = ecard::site(&client, &mut jar);
        ecard::fetch_page(&mut site, args.page, args.size).await?
    };

    if jar != original_cookies {
        session::update_cookies(&credential_store, &jar).map_err(store::to_app_error)?;
    }

    Ok(bill_table(&page, args.full))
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

fn format_time(time: DateTime) -> String {
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}:{:02}",
        time.year(),
        time.month(),
        time.day(),
        time.hour(),
        time.minute(),
        time.second()
    )
}

fn bill_row(bill: &Bill, full: bool) -> Vec<String> {
    let mut row = vec![
        bill.summary.clone(),
        bill.turnover_type.clone(),
        format!("￥{}", bill.amount),
        bill.balance
            .map_or_else(|| "-".to_owned(), |balance| format!("￥{balance}")),
        format_time(bill.time),
    ];
    if full {
        row.extend([
            optional_value(&bill.pay_name),
            optional_value(&bill.consume_type),
            optional_value(&bill.location),
            optional_value(&bill.remark),
            optional_value(&bill.order_id),
        ]);
    }
    row
}

fn optional_value(value: &Option<String>) -> String {
    value.as_deref().unwrap_or("-").to_owned()
}

fn bill_table(page: &BillPage, full: bool) -> Type {
    if page.records.is_empty() {
        return Hint::new(HintLevel::Info, "本页没有账单记录。").into();
    }

    let title = if page.pages > 0 {
        format!(
            "校园卡账单 · 第 {} / {} 页 · 共 {} 条",
            page.current, page.pages, page.total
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
    for bill in &page.records {
        table.push_row(bill_row(bill, full));
    }
    table.into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;

    use rust_decimal::Decimal;

    use crate::common::amount::Amount;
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
    fn formats_bill_table_with_pagination_and_amounts() {
        let table = bill_table(&sample_page(), false);
        let Type::Table(table) = table else {
            panic!("应为表格输出");
        };
        assert_eq!(table.index, Some(1));
        assert_eq!(table.headers, vec!["摘要", "类型", "金额", "余额", "时间"]);
        assert_eq!(
            table.rows[0],
            vec![
                "电子账户银行转账",
                "充值",
                "￥100.00",
                "￥124.33",
                "2001-12-26 00:00:00"
            ]
        );
        let human = table.human(&Theme::NoColor, 120);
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
    fn formats_full_bill_table_with_extra_fields() {
        let table = bill_table(&sample_page(), true);
        let Type::Table(table) = table else {
            panic!("应为表格输出");
        };
        assert_eq!(
            table.headers,
            vec![
                "摘要",
                "类型",
                "金额",
                "余额",
                "时间",
                "支付方式",
                "消费方式",
                "地点",
                "备注",
                "订单号"
            ]
        );
        assert_eq!(
            table.rows[1],
            vec![
                "示例食堂",
                "消费",
                "￥10.00",
                "￥24.33",
                "2001-12-26 00:00:00",
                "电子账户消费",
                "手机NFC",
                "1-101",
                "示例备注",
                "ORDER-0002"
            ]
        );
        assert_eq!(table.rows[0][6], "-");
    }

    #[test]
    fn formats_empty_bill_page_as_hint() {
        let page = BillPage {
            current: 1,
            size: 20,
            total: 0,
            pages: 0,
            records: Vec::new(),
        };
        let Type::Hint(hint) = bill_table(&page, false) else {
            panic!("应为提示输出");
        };
        assert!(hint.message.contains("没有账单"));
    }

    #[test]
    fn amount_parsing_helpers_are_consistent() {
        assert_eq!(
            Amount::from_str("10.00").expect("金额"),
            Amount::new(Decimal::new(1000, 2))
        );
    }
}
