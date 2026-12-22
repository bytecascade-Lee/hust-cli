//! 构建态

/// 是否发布态
pub const IS_PROD: bool = cfg!(mode = "prod");

/// 构建态标识
pub const MODE: &str = if IS_PROD { "prod" } else { "dev" };
