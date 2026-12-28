//! 集成测试公共模块

// 每个集成测试只使用其中一部分辅助函数，未使用的辅助项不应触发 dead_code
#![allow(dead_code)]

pub mod app_paths;
pub mod cli;
pub mod cookies;
pub mod fixtures;
pub mod sites;
