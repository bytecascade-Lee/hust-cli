//! serde 反序列化辅助

use serde::{Deserialize, Deserializer};

#[derive(Deserialize)]
#[serde(untagged)]
enum Numberish {
    Number(u64),
    String(String),
    Null,
}

/// 将数字、数字字符串或 `null` 反序列化为 `Option<u32>`
pub fn deserialize_optional_u32<'de, D>(deserializer: D) -> Result<Option<u32>, D::Error>
where
    D: Deserializer<'de>,
{
    match Numberish::deserialize(deserializer)? {
        Numberish::Number(value) => u32::try_from(value)
            .map(Some)
            .map_err(|_| serde::de::Error::custom(format!("数值超出范围：{value}"))),
        Numberish::String(text) => {
            let trimmed = text.trim();
            if trimmed.is_empty() {
                return Ok(None);
            }
            trimmed
                .parse::<u32>()
                .map(Some)
                .map_err(|_| serde::de::Error::custom(format!("无效的数字：{text}")))
        }
        Numberish::Null => Ok(None),
    }
}

/// 将数字、数字字符串或 `null` 反序列化为 `u32`；空值按 0 处理
pub fn deserialize_u32_or_zero<'de, D>(deserializer: D) -> Result<u32, D::Error>
where
    D: Deserializer<'de>,
{
    Ok(deserialize_optional_u32(deserializer)?.unwrap_or_default())
}
