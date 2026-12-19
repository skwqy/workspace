//! # Rust 重学工程（rust-relearn）
//!
//! 这是一个**对照式**的 Rust 学习工程：先读 TRPL（《Rust 程序设计语言》中文版）对应章节，
//! 再打开同编号的模块看可运行代码与注释；读完 TRPL 后按 Rustonomicon 顺序读 `nomicon` 模块；
//! 最后读 `modern` 模块，把知识更新到 **Rust 2024 Edition + Rust 1.85–1.100**。
//!
//! ## 从哪里开始
//!
//! 1. 打开项目根目录的 `README.md`：有完整路线、章节映射表、RustRover 使用提示。
//! 2. 终端运行 `cargo test`：所有章节的单元测试 + 文档测试（含故意编译失败的示例）都会跑。
//! 3. 终端运行 `cargo run --bin tour`：按章节运行打印式演示，例如：
//!    - `cargo run --bin tour -- 04`（TRPL 第 4 章：所有权）
//!    - `cargo run --bin tour -- all`（TRPL 安全部分全部章节）
//!    - `cargo run --bin tour -- nomicon`（Rustonomicon 全部主题）
//!    - `cargo run --bin tour -- modern`（2024 Edition 与现代 std）
//! 4. 每个模块顶部的 `//!` 文档都写了：对应阅读链接、本章要点、容易踩的坑、运行方式。
//!
//! ## 目录结构
//!
//! - [`trpl`]：TRPL 第 2–20 章对照代码（第 12 章在 [`minigrep`]，第 20 章在 [`web_server`]）。
//! - [`nomicon`]：Rustonomicon 主题（布局、生命周期与型变、转换、`MaybeUninit`、Drop/unwind、FFI、并发、手写 `MiniVec`）。
//! - [`modern`]：Rust 2024 Edition 迁移、1.85–1.100 新 API、async 原理、`Allocator` 与 `DropGuard`、Cargo 工程化。
//!
//! ## 编译基线
//!
//! `edition = "2024"`、`rust-version = "1.100"`，使用零第三方依赖的 std 实现。
//! 工程内用到的 1.100 稳定 API（如 `!`、`std::alloc::Allocator`、`DropGuard`、`Box::map`）
//! 需要 Rust **1.100.0 或更新**；更旧的工具链会在编译时报错，这本身就是版本意识的一部分。

#![doc(html_root_url = "https://docs.rs/rust-relearn")]

pub mod minigrep;
pub mod modern;
pub mod nomicon;
pub mod trpl;
pub mod web_server;
