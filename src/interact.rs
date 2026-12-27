//! 交互式输入抽象

pub mod terminal;

use crate::error::AppError;

/// 选择项
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub label: String,
}

impl Choice {
    pub fn new(label: impl Into<String>) -> Self {
        Self {
            label: label.into(),
        }
    }
}

/// 终端交互接口
///
/// 业务 workflow 只依赖此接口，终端实现与测试替身可替换。
pub trait Prompt {
    /// 当前环境是否允许交互
    fn available(&self) -> bool;

    /// 选择一个选项，返回选项下标
    fn select(
        &mut self,
        prompt: &str,
        choices: &[Choice],
        default: Option<usize>,
    ) -> Result<usize, AppError>;

    /// 确认操作
    fn confirm(&mut self, prompt: &str, default: bool) -> Result<bool, AppError>;
}

/// 明确禁用的交互实现
#[derive(Debug, Clone, Copy, Default)]
pub struct UnavailablePrompt;

impl Prompt for UnavailablePrompt {
    fn available(&self) -> bool {
        false
    }

    fn select(
        &mut self,
        _prompt: &str,
        _choices: &[Choice],
        _default: Option<usize>,
    ) -> Result<usize, AppError> {
        Err(AppError::interactive("当前终端不支持交互输入"))
    }

    fn confirm(&mut self, _prompt: &str, _default: bool) -> Result<bool, AppError> {
        Err(AppError::interactive("当前终端不支持交互输入"))
    }
}
