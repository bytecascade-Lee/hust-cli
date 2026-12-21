//! 学期代码

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// 学期代码（mhub / hubs 接口 `XQH` 字段）
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct SemesterCode(String);

impl SemesterCode {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for SemesterCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl FromStr for SemesterCode {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            return Err("学期代码不能为空".to_owned());
        }
        Ok(Self(trimmed.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_semester_code() {
        let code: SemesterCode = " 20252 ".parse().expect("解析学期代码");
        assert_eq!(code.as_str(), "20252");
        assert_eq!(code.to_string(), "20252");
        assert!("   ".parse::<SemesterCode>().is_err());
    }
}
