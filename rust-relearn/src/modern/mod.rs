//! # 第三部分：现代 Rust（2024 Edition + Rust 1.85–1.100）
//!
//! 前两部分对应两本“经典读物”，但它们的正文跟不上最近的编译器。本目录补齐三块：
//!
//! | 专题 | 内容 | 代码入口 | 运行 |
//! |------|------|----------|------|
//! | 01 | Rust 2024 Edition 迁移：作用域、`unsafe`、匹配 Ergonomics、RPIT 捕获、`gen` 关键字 | [`m01_edition_2024`] | `tour modern 01` |
//! | 02 | 1.85 → 1.100 稳定 API 逐个演示（含 `!`、`Allocator`、`DropGuard`、`Box::map` 等） | [`m02_releases`] | `tour modern 02` |
//! | 03 | `async`/`Future` 原理：手写状态机、`Pin`、自引用、最小 `block_on`、async 闭包 | [`m03_async_future`] | `tour modern 03` |
//! | 04 | Cargo 与工具链：edition / MSRV / lints / features / profile / doctest / clippy | [`m04_cargo_tooling`] | `tour modern 04` |
//!
//! ## 怎么和前面两部分配合读
//!
//! - **读完 TRPL 第 4、6、10、19 章后**看 `m01`：它解释的正是那些“书本写法在新版报错”的地方。
//! - **每读完一个 TRPL 主题**，翻 `m02` 对应版本条目：看标准库这几年补了哪些更方便/更安全的 API。
//! - **读完 TRPL 第 16 章（并发）与第 17 章后**看 `m03`：标准库没有内置异步运行时，
//!   理解 `Future` 是一个可以被手动 `poll` 的状态机，比记 `tokio::spawn` 更重要。
//! - **Cargo 配置随时查 `m04`**：它同时是本工程 `Cargo.toml` 的说明书。
//!
//! ## 版本基线说明
//!
//! 本工程以 **Rust 1.100.1** 验证。下表里的“稳定版本”都通过 `rust-src` 的
//! `#[stable(feature = ..., since = "...")]` 标注核对过，而不是凭记忆写的：
//!
//! - 如果注释写“1.92 稳定”，用 1.91 编译对应示例会直接报“找不到该方法/没有该关联项”，
//!   这恰好是练习“看编译器提示查版本”的好机会。
//! - 只有 **1.100** 之后的 nightly 才有的东西（`gen` 块、`async gen`、`allocator_api` 的扩展等）
//!   本工程不写，避免示例依赖 nightly 特性。

pub mod m01_edition_2024;
pub mod m02_releases;
pub mod m03_async_future;
pub mod m04_cargo_tooling;

/// 一个现代 Rust 专题的目录项。
#[derive(Debug, Clone, Copy)]
pub struct ModernTopic {
    /// 两位编号，如 `"01"`。
    pub key: &'static str,
    /// 标题。
    pub title: &'static str,
    /// 演示函数。
    pub run: fn(),
}

/// 全部现代 Rust 专题。
pub const TOPICS: &[ModernTopic] = &[
    ModernTopic {
        key: "01",
        title: "Modern 01 · Rust 2024 Edition 迁移对照",
        run: m01_edition_2024::demo,
    },
    ModernTopic {
        key: "02",
        title: "Modern 02 · Rust 1.85–1.100 稳定 API 巡礼",
        run: m02_releases::demo,
    },
    ModernTopic {
        key: "03",
        title: "Modern 03 · async/Future 原理与手写执行器",
        run: m03_async_future::demo,
    },
    ModernTopic {
        key: "04",
        title: "Modern 04 · Cargo 工程化与工具链",
        run: m04_cargo_tooling::demo,
    },
];

/// 按编号查找并运行一个现代 Rust 专题。
pub fn run_topic(key: &str) -> bool {
    let Some(topic) = TOPICS.iter().find(|topic| topic.key == key) else {
        return false;
    };
    println!("\n========== {} ==========", topic.title);
    (topic.run)();
    true
}
