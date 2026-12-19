//! # TRPL 第 14 章 · Cargo 与 crates.io
//!
//! **对应阅读**：[更多关于 Cargo 和 crates.io 的内容](https://kaisery.github.io/trpl-zh-cn/ch14-00-more-about-cargo.html)
//!
//! ## 先带走这三件事
//!
//! 1. **profile 控制优化**：`dev` 默认优化级别 0 + `debug-assertions`；`release` 默认 `opt-level = 3`、关闭调试断言。
//!    1.86 起 `-O` 等价于 `opt-level = 3`。
//! 2. **发布用 `cargo publish` / `cargo doc` / `cargo install`**；本工程是学习工程，`publish = false` 防止误发。
//! 3. **feature 是加性的**：打开一个 feature 只能“增加能力”，不能让默认行为悄悄改变语义。
//!
//! ## 代码地图（本章代码很少，重点在 `Cargo.toml` 与命令）
//!
//! - [`package_name`] / [`package_version`]：`env!` 在编译期读取 `Cargo.toml` 元数据。
//! - [`is_debug_build`]：`cfg!(debug_assertions)` 区分 dev/release。
//! - [`extra_section_status`]：本工程自定义 feature `extra-section` 是否启用。
//! - [`roadmap`]：本章应该亲手敲过的 Cargo 命令清单。
//!
//! 本工程的 `Cargo.toml` 还额外演示了：
//! - `[lints.rust] unsafe_op_in_unsafe_fn = "deny"`（2024 Edition 的合适配置）；
//! - `[features] default = []` + `extra-section`；
//! - 一个 package 同时有库与多个二进制（`[lib]` + `[[bin]]`）。
//!
//! ## 常用命令
//!
//! ```text
//! cargo check                 # 快速类型检查，不生成可执行文件
//! cargo clippy --all-targets  # lint（包括测试与示例）
//! cargo fmt --check           # 格式检查
//! cargo test --doc            # 只跑文档测试
//! cargo test --features extra-section
//! cargo doc --no-deps --open  # 生成并打开文档
//! cargo tree -e features      # 查看依赖与 feature 来源
//! cargo run --bin tour -- 14
//! ```
//!
//! ## 运行
//!
//! `cargo run --bin tour -- 14`；测试：`cargo test trpl::ch14_cargo`

/// 包名（来自 `Cargo.toml`，编译期常量）。
pub fn package_name() -> &'static str {
    env!("CARGO_PKG_NAME")
}

/// 包版本（来自 `Cargo.toml`）。
pub fn package_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// 当前是否为带调试断言的构建（`cargo test` / `cargo run` 默认是）。
pub fn is_debug_build() -> bool {
    cfg!(debug_assertions)
}

/// 本工程自定义 feature 的状态。
pub fn extra_section_status() -> &'static str {
    #[cfg(feature = "extra-section")]
    {
        "enabled（cargo run ... --features extra-section 或 --all-features）"
    }
    #[cfg(not(feature = "extra-section"))]
    {
        "disabled（默认；用 --features extra-section 启用）"
    }
}

/// 本章建议亲手操作的 Cargo 命令。
pub fn roadmap() -> [&'static str; 7] {
    [
        "cargo new demo --lib && cd demo && cargo add 一个你了解的 crate（先看 MSRV 与 feature）",
        "cargo build --release 后比较二进制大小与 opt-level 设置",
        "cargo test -- --nocapture 观察测试输出顺序",
        "cargo doc --open 查看 rustdoc 里自己写的文档和文档测试",
        "cargo tree -e features 检查一个依赖打开了哪些 feature、来自哪里",
        "在 [features] 里加一个开关，用 cargo test --features xxx 验证没有破坏默认构建",
        "cargo publish --dry-run 只有在确认 package 元信息完整且允许发布后才执行",
    ]
}

/// 演示。
pub fn demo() {
    println!(
        "[ch14] package = {} v{}（debug={}，rust-version = {}）",
        package_name(),
        package_version(),
        is_debug_build(),
        env!("CARGO_PKG_RUST_VERSION")
    );
    println!("[ch14] feature extra-section = {}", extra_section_status());
    println!(
        "[ch14] rustc = {}",
        option_env!("RUSTC_VERSION").unwrap_or("未设置 RUSTC_VERSION 环境变量")
    );
    for (index, step) in roadmap().iter().enumerate() {
        println!("[ch14] {}. {step}", index + 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cargo_env_is_available_at_compile_time() {
        assert_eq!(package_name(), "rust-relearn");
        assert!(!package_version().is_empty());
        assert!(package_version().starts_with("0.1."));
    }

    #[test]
    fn debug_flag_matches_test_profile() {
        // `cargo test` 默认使用 dev profile，所以 debug_assertions 为 true。
        assert!(is_debug_build());
    }

    #[test]
    fn feature_flag_changes_only_the_status() {
        let status = extra_section_status();
        if cfg!(feature = "extra-section") {
            assert!(status.starts_with("enabled"));
        } else {
            assert!(status.starts_with("disabled"));
        }
    }

    #[test]
    fn roadmap_has_content() {
        assert_eq!(roadmap().len(), 7);
        assert!(roadmap().iter().all(|line| !line.is_empty()));
    }
}
