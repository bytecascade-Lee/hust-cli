//! 金额类型
//!
//! 校园接口通常以十进制字符串返回金额，统一用 `Amount` 承载，内部为 `Decimal`。

use std::fmt;
use std::ops::Deref;
use std::str::FromStr;

use rust_decimal::Decimal;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// 十进制金额
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Amount(Decimal);

impl Amount {
    pub fn new(value: Decimal) -> Self {
        Self(value)
    }

    pub fn into_decimal(self) -> Decimal {
        self.0
    }
}

impl Deref for Amount {
    type Target = Decimal;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl fmt::Display for Amount {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}

impl FromStr for Amount {
    type Err = rust_decimal::Error;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Decimal::from_str(value.trim()).map(Self)
    }
}

impl Serialize for Amount {
    fn serialize<S>(&self, serializer: S) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        serializer.collect_str(&self.0)
    }
}

impl<'de> Deserialize<'de> for Amount {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let text = String::deserialize(deserializer)?;
        text.parse().map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_displays_decimal_amounts() {
        let amount: Amount = "12.30".parse().expect("解析金额");
        assert_eq!(amount.to_string(), "12.30");
        assert_eq!(amount.into_decimal(), Decimal::new(1230, 2));
        assert_eq!(
            " 0.50 ".parse::<Amount>().expect("带空白金额").to_string(),
            "0.50"
        );
    }

    #[test]
    fn rejects_invalid_amounts() {
        assert!("abc".parse::<Amount>().is_err());
        assert!("".parse::<Amount>().is_err());
    }

    #[test]
    fn serde_round_trips_as_string() {
        let amount: Amount = serde_json::from_str(r#""99.90""#).expect("反序列化金额");
        assert_eq!(amount.to_string(), "99.90");
        assert_eq!(
            serde_json::to_string(&amount).expect("序列化金额"),
            r#""99.90""#
        );
        assert!(serde_json::from_str::<Amount>("99.90").is_err());
    }
}
