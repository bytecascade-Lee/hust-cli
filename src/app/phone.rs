//! phone 命令处理

use std::path::Path;

use crate::app::open_store;
use crate::auth::{session, store};
use crate::cli::phone::PhoneArgs;
use crate::error::AppError;
use crate::output::{Hint, HintLevel, Table, Type};
use crate::providers::hkwxy;
use crate::providers::phone::{self, PhoneEntry};
use crate::state::http::HttpClient;

pub async fn run(args: PhoneArgs, dump_dir: Option<&Path>) -> Result<Type, AppError> {
    let credential_store = open_store();

    let Some(saved) = session::load(&credential_store).map_err(store::to_app_error)? else {
        return Err(AppError::auth_required("未登录").with_hint("运行 hust auth login"));
    };
    let original_cookies = saved.cookies.clone();
    let mut jar = saved.cookies;
    let client = HttpClient::with_dump_dir(dump_dir)?;
    let keyword = args.keyword.as_deref().map(str::trim).unwrap_or("");

    let entries = {
        let mut site = hkwxy::site(&client, &mut jar);
        phone::fetch_phones(&mut site, keyword).await?
    };

    if jar != original_cookies {
        session::update_cookies(&credential_store, &jar).map_err(store::to_app_error)?;
    }

    Ok(phone_table(&entries, keyword))
}

fn phone_table(entries: &[PhoneEntry], keyword: &str) -> Type {
    if entries.is_empty() {
        let message = if keyword.is_empty() {
            "未查询到电话信息。".to_owned()
        } else {
            format!("未查询到与「{keyword}」匹配的电话。")
        };
        return Hint::new(HintLevel::Info, message).into();
    }

    let title = if keyword.is_empty() {
        format!("全校电话 · 共 {} 条", entries.len())
    } else {
        format!("全校电话 · {keyword} · 共 {} 条", entries.len())
    };
    let mut table = Table::new(title, ["单位名称", "电话"]).index(1);
    for entry in entries {
        table.push_row([entry.unit_name.clone(), entry.telephone.clone()]);
    }
    table.into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::output::{Render, Theme};

    fn sample_entries() -> Vec<PhoneEntry> {
        vec![PhoneEntry {
            unit_name: "示例单位".to_owned(),
            telephone: "0000-0000".to_owned(),
        }]
    }

    #[test]
    fn formats_phone_table_with_keyword_count() {
        let text = phone_table(&sample_entries(), "示例").human(&Theme::NoColor, 100);
        assert!(text.contains("全校电话 · 示例 · 共 1 条"), "{text}");
        assert!(text.contains("单位名称"), "{text}");
        assert!(text.contains("示例单位"), "{text}");
        assert!(text.contains("0000-0000"), "{text}");
    }

    #[test]
    fn formats_empty_phone_as_hint() {
        let text = phone_table(&[], "不存在").human(&Theme::NoColor, 80);
        assert!(text.contains("未查询到与「不存在」匹配的电话"), "{text}");
    }
}
