//! 系统平台与目标信息

use std::fmt;

use serde::{Deserialize, Serialize};

/// 操作系统
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OS {
    Windows,
    MacOS,
    Linux,
}

impl fmt::Display for OS {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Windows => "Windows",
            Self::MacOS => "MacOS",
            Self::Linux => "Linux",
        })
    }
}

/// 处理器架构
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Arch {
    X86_64,
    Arm64,
}

impl fmt::Display for Arch {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::X86_64 => "X86_64",
            Self::Arm64 => "Arm64",
        })
    }
}

#[cfg(target_os = "windows")]
pub const CURRENT_OS: OS = OS::Windows;
#[cfg(target_os = "macos")]
pub const CURRENT_OS: OS = OS::MacOS;
#[cfg(target_os = "linux")]
pub const CURRENT_OS: OS = OS::Linux;
#[cfg(not(any(target_os = "windows", target_os = "macos", target_os = "linux")))]
compile_error!("hust-cli 仅支持 Windows、macOS 与 Linux");

#[cfg(target_arch = "x86_64")]
pub const CURRENT_ARCH: Arch = Arch::X86_64;
#[cfg(target_arch = "aarch64")]
pub const CURRENT_ARCH: Arch = Arch::Arm64;
#[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
compile_error!("hust-cli 仅支持 x86_64 与 aarch64 架构");

/// 当前编译目标三元组
pub const TARGET: &str = env!("HUST_CLI_TARGET");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_and_serde_are_stable() {
        assert_eq!(OS::Windows.to_string(), "Windows");
        assert_eq!(OS::MacOS.to_string(), "MacOS");
        assert_eq!(OS::Linux.to_string(), "Linux");
        assert_eq!(Arch::X86_64.to_string(), "X86_64");
        assert_eq!(Arch::Arm64.to_string(), "Arm64");

        assert_eq!(serde_json::to_string(&OS::MacOS).unwrap(), "\"macos\"");
        assert_eq!(serde_json::to_string(&Arch::X86_64).unwrap(), "\"x86_64\"");
        assert_eq!(
            serde_json::from_str::<Arch>("\"arm64\"").unwrap(),
            Arch::Arm64
        );
    }
}
