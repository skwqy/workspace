//! # 第一部分：TRPL 中文版对照代码
//!
//! 对应阅读材料：<https://kaisery.github.io/trpl-zh-cn/title-page.html>
//!
//! 每个章节模块顶部的文档都按统一结构组织：
//!
//! 1. **对应阅读**：TRPL 原书章节链接。
//! 2. **先带走这三件事**：只记三条最重要的结论。
//! 3. **代码地图**：模块里有哪些东西、按什么顺序看。
//! 4. **常见坑**：编译器报错时优先回忆的点。
//! 5. **运行**：`tour` 或 `cargo test` 命令。
//!
//! | 章节 | 主题 | 代码入口 | 运行 |
//! |------|------|----------|------|
//! | 第 1 章 | 环境、Cargo、Hello World | 根目录 `Cargo.toml`、`src/bin/tour.rs`、`README.md` | `cargo run --bin tour` |
//! | 第 2 章 | 猜数字游戏 | [`ch02_guessing_game`] | `tour 02` / `examples/guessing_game.rs` |
//! | 第 3 章 | 常见编程概念 | [`ch03_basics`] | `tour 03` |
//! | 第 4 章 | 认识所有权 | [`ch04_ownership`] | `tour 04` |
//! | 第 5 章 | 使用结构体 | [`ch05_structs`] | `tour 05` |
//! | 第 6 章 | 枚举与模式匹配 | [`ch06_enums`] | `tour 06` |
//! | 第 7 章 | 包、crate 与模块 | [`ch07_modules`] | `tour 07` |
//! | 第 8 章 | 常见集合 | [`ch08_collections`] | `tour 08` |
//! | 第 9 章 | 错误处理 | [`ch09_errors`] | `tour 09` |
//! | 第 10 章 | 泛型、trait 与生命周期 | [`ch10_generics_traits`] | `tour 10` |
//! | 第 11 章 | 编写自动化测试 | [`ch11_testing`] | `tour 11` |
//! | 第 12 章 | I/O 项目：`minigrep` | [`minigrep`](crate::minigrep) | `tour 12` / `cargo run --bin minigrep -- ...` |
//! | 第 13 章 | 迭代器与闭包 | [`ch13_closures_iterators`] | `tour 13` |
//! | 第 14 章 | Cargo 与 crates.io | [`ch14_cargo`] | `tour 14` |
//! | 第 15 章 | 智能指针 | [`ch15_smart_pointers`] | `tour 15` |
//! | 第 16 章 | 无畏并发 | [`ch16_concurrency`] | `tour 16` |
//! | 第 17 章 | 面向对象特性 | [`ch17_oop`] | `tour 17` |
//! | 第 18 章 | 模式与匹配 | [`ch18_patterns`] | `tour 18` |
//! | 第 19 章 | 高级特性 | [`ch19_advanced`] | `tour 19` |
//! | 第 20 章 | 多线程 Web 服务器 | [`web_server`](crate::web_server) | `tour 20` / `cargo run --bin webserver` |
//!
//! > 学习建议：**先看 `tour` 输出，再打开对应模块逐段读注释，最后改一点代码并跑 `cargo test`。**
//! > 只读代码不运行，记忆保持率远低于“读—改—跑—错—再改”。

pub mod ch02_guessing_game;
pub mod ch03_basics;
pub mod ch04_ownership;
pub mod ch05_structs;
pub mod ch06_enums;
pub mod ch07_modules;
pub mod ch08_collections;
pub mod ch09_errors;
pub mod ch10_generics_traits;
pub mod ch11_testing;
pub mod ch13_closures_iterators;
pub mod ch14_cargo;
pub mod ch15_smart_pointers;
pub mod ch16_concurrency;
pub mod ch17_oop;
pub mod ch18_patterns;
pub mod ch19_advanced;

/// `tour` 程序使用的一张“章节目录表”。
#[derive(Debug, Clone, Copy)]
pub struct TourEntry {
    /// 章节编号，如 `"04"`。
    pub key: &'static str,
    /// 打印的章节标题。
    pub title: &'static str,
    /// 演示函数。
    pub run: fn(),
}

fn ch12_demo() {
    crate::minigrep::demo();
}

fn ch20_demo() {
    crate::web_server::demo();
}

/// TRPL 全部章节（第 1 章是环境与 Cargo，不需要单独演示）。
pub const CHAPTERS: &[TourEntry] = &[
    TourEntry {
        key: "02",
        title: "TRPL 第 2 章 · 猜数字游戏",
        run: ch02_guessing_game::demo,
    },
    TourEntry {
        key: "03",
        title: "TRPL 第 3 章 · 常见编程概念",
        run: ch03_basics::demo,
    },
    TourEntry {
        key: "04",
        title: "TRPL 第 4 章 · 所有权与借用",
        run: ch04_ownership::demo,
    },
    TourEntry {
        key: "05",
        title: "TRPL 第 5 章 · 结构体与方法",
        run: ch05_structs::demo,
    },
    TourEntry {
        key: "06",
        title: "TRPL 第 6 章 · 枚举与模式匹配",
        run: ch06_enums::demo,
    },
    TourEntry {
        key: "07",
        title: "TRPL 第 7 章 · 模块与可见性",
        run: ch07_modules::demo,
    },
    TourEntry {
        key: "08",
        title: "TRPL 第 8 章 · 集合：Vec / String / HashMap",
        run: ch08_collections::demo,
    },
    TourEntry {
        key: "09",
        title: "TRPL 第 9 章 · 错误处理与 ? 运算符",
        run: ch09_errors::demo,
    },
    TourEntry {
        key: "10",
        title: "TRPL 第 10 章 · 泛型、trait 与生命周期",
        run: ch10_generics_traits::demo,
    },
    TourEntry {
        key: "11",
        title: "TRPL 第 11 章 · 自动化测试",
        run: ch11_testing::demo,
    },
    TourEntry {
        key: "12",
        title: "TRPL 第 12 章 · I/O 项目 minigrep",
        run: ch12_demo,
    },
    TourEntry {
        key: "13",
        title: "TRPL 第 13 章 · 闭包与迭代器",
        run: ch13_closures_iterators::demo,
    },
    TourEntry {
        key: "14",
        title: "TRPL 第 14 章 · Cargo 与工程化",
        run: ch14_cargo::demo,
    },
    TourEntry {
        key: "15",
        title: "TRPL 第 15 章 · 智能指针",
        run: ch15_smart_pointers::demo,
    },
    TourEntry {
        key: "16",
        title: "TRPL 第 16 章 · 无畏并发",
        run: ch16_concurrency::demo,
    },
    TourEntry {
        key: "17",
        title: "TRPL 第 17 章 · 面向对象与状态模式",
        run: ch17_oop::demo,
    },
    TourEntry {
        key: "18",
        title: "TRPL 第 18 章 · 模式与匹配",
        run: ch18_patterns::demo,
    },
    TourEntry {
        key: "19",
        title: "TRPL 第 19 章 · 高级特性",
        run: ch19_advanced::demo,
    },
    TourEntry {
        key: "20",
        title: "TRPL 第 20 章 · 多线程 Web 服务器",
        run: ch20_demo,
    },
];

/// 按两位编号（如 `"04"`）查找并运行一个 TRPL 章节。
pub fn run_chapter(key: &str) -> bool {
    let Some(entry) = CHAPTERS.iter().find(|entry| entry.key == key) else {
        return false;
    };
    println!("\n========== {} ==========", entry.title);
    (entry.run)();
    true
}
