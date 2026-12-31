//! 项目主页命令

use serde::Serialize;

use crate::cli::homepage::HomepageArgs;
use crate::error::AppError;
use crate::output::{Card, Output, Type};

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct HomepageData {
    pub repo: &'static str,
    pub url: &'static str,
}

impl From<&HomepageData> for Type {
    fn from(data: &HomepageData) -> Self {
        Card::new("项目主页")
            .entry("仓库", data.repo)
            .entry("地址", data.url)
            .into()
    }
}

pub fn run(args: HomepageArgs) -> Result<Output, AppError> {
    let repo = args.repo;
    let url = repo.url();
    webbrowser::open(url).map_err(|error| {
        AppError::other(format!("无法在默认浏览器中打开主页：{error}"))
            .with_hint(format!("可手动访问 {url}"))
    })?;
    let data = HomepageData {
        repo: repo.name(),
        url,
    };
    Output::new(&data, &data)
}
