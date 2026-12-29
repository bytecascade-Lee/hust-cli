//! 基于 dialoguer 的终端交互实现

use dialoguer::console::Term;
use dialoguer::{Confirm, Select};

use super::{Choice, Prompt};
use crate::error::AppError;

/// 终端交互实现，提示写入 stderr
pub struct TerminalPrompt {
    available: bool,
    term: Term,
}

impl TerminalPrompt {
    pub fn new(available: bool) -> Self {
        Self {
            available,
            term: Term::stderr(),
        }
    }

    fn ensure_available(&self) -> Result<(), AppError> {
        if self.available {
            Ok(())
        } else {
            Err(AppError::interactive("当前终端不支持交互输入"))
        }
    }
}

impl Prompt for TerminalPrompt {
    fn available(&self) -> bool {
        self.available
    }

    fn select(
        &mut self,
        prompt: &str,
        choices: &[Choice],
        default: Option<usize>,
    ) -> Result<usize, AppError> {
        self.ensure_available()?;
        if choices.is_empty() {
            return Err(AppError::other("没有可供选择的选项"));
        }
        let default_index = default.unwrap_or(0).min(choices.len() - 1);
        let labels = choices.iter().map(|choice| choice.label.as_str());
        let result = Select::new()
            .with_prompt(prompt)
            .items(labels)
            .default(default_index)
            .interact_on_opt(&self.term);
        match result {
            Ok(Some(index)) => Ok(index),
            Ok(None) => Err(cancelled()),
            Err(error) if is_interrupted(&error) => Err(cancelled()),
            Err(error) => Err(AppError::other(format!("交互选择失败：{error}"))),
        }
    }

    fn confirm(&mut self, prompt: &str, default: bool) -> Result<bool, AppError> {
        self.ensure_available()?;
        let result = Confirm::new()
            .with_prompt(prompt)
            .default(default)
            .interact_on_opt(&self.term);
        match result {
            Ok(Some(value)) => Ok(value),
            Ok(None) => Err(cancelled()),
            Err(error) if is_interrupted(&error) => Err(cancelled()),
            Err(error) => Err(AppError::other(format!("交互确认失败：{error}"))),
        }
    }
}

fn cancelled() -> AppError {
    AppError::interactive("已取消交互")
}

fn is_interrupted(error: &dialoguer::Error) -> bool {
    matches!(error, dialoguer::Error::IO(io) if io.kind() == std::io::ErrorKind::Interrupted)
}
