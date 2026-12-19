# rust-relearn 学习清单（可逐项打勾）

> 用法：按顺序读文章 → 打开对应源码文件看顶部 `//!` 导读 → 运行演示 → 做「动手」一栏 → 打勾。
> 命令中的 `tour xxx` 是 `cargo run --bin tour -- xxx` 的简写，工作目录均为 `D:\code\workspace\rust-relearn`。

## 阶段 0 · 环境与工具链

- [ ] `rustc --version` 与 `cargo --version` 均为 **1.100.1**（或更新）
- [ ] 在 RustRover 打开 `D:\code\workspace\rust-relearn`，Cargo 同步成功
- [ ] 运行 `cargo test`，全部通过（1 个 `#[ignore]` 测试被跳过属正常）
- [ ] 运行 `cargo run --bin tour -- help` 与 `cargo run --bin tour -- list`，知道有哪些条目
- [ ] 阅读 `Cargo.toml` 与 `README.md` 第 1、7 节

## 阶段 1 · TRPL（第 1–20 章）

阅读入口：<https://kaisery.github.io/trpl-zh-cn/title-page.html>

| 打勾 | 章 | 阅读 | 源码 / 入口 | 演示 | 动手试一试 |
|------|----|------|-------------|------|------------|
| [ ] | 1 | [入门](https://kaisery.github.io/trpl-zh-cn/ch01-00-getting-started.html) | `Cargo.toml`、`src/bin/tour.rs` | `tour help` | 在 `Cargo.toml` 里找到 lib、3 个 bin、lints、feature 各在哪 |
| [ ] | 2 | [猜数字](https://kaisery.github.io/trpl-zh-cn/ch02-00-guessing-game-tutorial.html) | `src/trpl/ch02_guessing_game.rs` | `tour 02` | `cargo run --example guessing_game` 玩一局；把 secret 范围改小 |
| [ ] | 3 | [常见概念](https://kaisery.github.io/trpl-zh-cn/ch03-00-common-programming-concepts.html) | `src/trpl/ch03_basics.rs` | `tour 03` | 改 `fibonacci(10)` 的输入并更新测试 |
| [ ] | 4 | [所有权](https://kaisery.github.io/trpl-zh-cn/ch04-00-understanding-ownership.html) | `src/trpl/ch04_ownership.rs` | `tour 04` | 阅读顶部 5 个 `compile_fail` 示例，其中一个改成正确写法 |
| [ ] | 5 | [结构体](https://kaisery.github.io/trpl-zh-cn/ch05-00-structs.html) | `src/trpl/ch05_structs.rs` | `tour 05` | 给 `Rectangle` 加一个 `perimeter` 方法并写测试 |
| [ ] | 6 | [枚举与匹配](https://kaisery.github.io/trpl-zh-cn/ch06-00-enums.html) | `src/trpl/ch06_enums.rs` | `tour 06` | 给 `Message` 加一个变体，看 `match` 如何提示补分支 |
| [ ] | 7 | [模块](https://kaisery.github.io/trpl-zh-cn/ch07-00-managing-growing-projects-with-packages-crates-and-modules.html) | `src/trpl/ch07_modules.rs` | `tour 07` | 把 `note_for_manager` 改成 `pub` 观察可见性变化（读完改回） |
| [ ] | 8 | [集合](https://kaisery.github.io/trpl-zh-cn/ch08-00-common-collections.html) | `src/trpl/ch08_collections.rs` | `tour 08` | 给 `median_and_mode` 换一组数据（含重复值） |
| [ ] | 9 | [错误处理](https://kaisery.github.io/trpl-zh-cn/ch09-00-error-handling.html) | `src/trpl/ch09_errors.rs` | `tour 09` | 用 `?` 写一个返回 `Result<(), PortError>` 的小函数 |
| [ ] | 10 | [泛型/trait/生命周期](https://kaisery.github.io/trpl-zh-cn/ch10-00-generics.html) | `src/trpl/ch10_generics_traits.rs` | `tour 10` | 给 `Summary` 加一个默认方法；给新类型实现它 |
| [ ] | 11 | [自动化测试](https://kaisery.github.io/trpl-zh-cn/ch11-00-testing-software.html) | `src/trpl/ch11_testing.rs` | `tour 11` | 写一个 `#[should_panic(expected = ...)]` 测试和返回 `Result` 的测试 |
| [ ] | 12 | [minigrep](https://kaisery.github.io/trpl-zh-cn/ch12-00-an-io-project.html) | `src/minigrep.rs`、`src/bin/minigrep.rs` | `tour 12` | `cargo run --bin minigrep -- "the" README.md -i`；再加一个命令行选项 |
| [ ] | 13 | [闭包与迭代器](https://kaisery.github.io/trpl-zh-cn/ch13-00-functional-features.html) | `src/trpl/ch13_closures_iterators.rs` | `tour 13` | 用 `scan` 或 `take_while` 改写 `iter_showcase` 的一行 |
| [ ] | 14 | [Cargo](https://kaisery.github.io/trpl-zh-cn/ch14-00-more-about-cargo.html) | `src/trpl/ch14_cargo.rs` | `tour 14` | 对比 `cargo build` 与 `cargo build --release` 的输出 |
| [ ] | 15 | [智能指针](https://kaisery.github.io/trpl-zh-cn/ch15-00-smart-pointers.html) | `src/trpl/ch15_smart_pointers.rs` | `tour 15` | `Rc<RefCell<_>>` 双重可变借用触发 panic，观察测试 |
| [ ] | 16 | [无畏并发](https://kaisery.github.io/trpl-zh-cn/ch16-00-concurrency.html) | `src/trpl/ch16_concurrency.rs` | `tour 16` | 用 `thread::scope` 重写一个小例子 |
| [ ] | 17 | [面向对象](https://kaisery.github.io/trpl-zh-cn/ch17-00-oop.html) | `src/trpl/ch17_oop.rs` | `tour 17` | 为状态机 `Post` 增加一个状态并补齐转换 |
| [ ] | 18 | [模式匹配](https://kaisery.github.io/trpl-zh-cn/ch18-00-patterns.html) | `src/trpl/ch18_patterns.rs` | `tour 18` | 给 `describe_slice` 增加一个分支（如 `[a, b, c]`） |
| [ ] | 19 | [高级特性](https://kaisery.github.io/trpl-zh-cn/ch19-00-advanced-features.html) | `src/trpl/ch19_advanced.rs` | `tour 19` | 写一个带 `macro_rules!` 的声明宏并加文档注释 |
| [ ] | 20 | [Web 服务器](https://kaisery.github.io/trpl-zh-cn/ch20-00-final-project-a-web-server.html) | `src/web_server.rs`、`src/bin/webserver.rs` | `tour 20` | `cargo run --bin webserver`，浏览器访问 `/` 与 `/sleep` 观察并发 |

## 阶段 2 · Rustonomicon（01–09）

阅读入口：<https://nomicon.purewhite.io/>

| 打勾 | 编号 | 主题 | 源码 | 演示 | 读完后能回答 |
|------|------|------|------|------|--------------|
| [ ] | 01 | Meet Safe and Unsafe | `src/nomicon/n01_safety.rs` | `tour nomicon 01` | 为什么 `split_at_mut` 的 unsafe 是 sound 的？ |
| [ ] | 02 | Data Layout | `src/nomicon/n02_layout.rs` | `tour nomicon 02` | `repr(C)` / `repr(packed)` / `repr(transparent)` 各解决什么问题？ |
| [ ] | 03 | Ownership and Lifetimes | `src/nomicon/n03_lifetimes.rs` | `tour nomicon 03` | 协变、逆变、不变分别什么时候破坏/保证健全性？ |
| [ ] | 04 | Type Conversions | `src/nomicon/n04_conversions.rs` | `tour nomicon 04` | `as`、`From`、`Deref` 强制转换、`transmute` 各自的边界？ |
| [ ] | 05 | Uninitialized Memory | `src/nomicon/n05_uninit.rs` | `tour nomicon 05` | `MaybeUninit` 什么时候可以 `assume_init`？panic 时如何避免 double-drop？ |
| [ ] | 06 | Drop、异常安全与泄漏 | `src/nomicon/n06_drop_unwind.rs` | `tour nomicon 06` | 为什么 `mem::forget` 是安全的？`Rc` 循环为何泄漏但安全？ |
| [ ] | 07 | FFI | `src/nomicon/n07_ffi.rs` | `tour nomicon 07` | 为什么不能让 panic 跨过 `extern "C"` 边界？`CString` 所有权如何转交？ |
| [ ] | 08 | UnsafeCell 与并发 | `src/nomicon/n08_concurrency.rs` | `tour nomicon 08` | `SpinLock` 为什么需要 `UnsafeCell`？Acquire/Release 配对建立什么保证？ |
| [ ] | 09 | 手写 MiniVec | `src/nomicon/n09_minivec.rs` | `tour nomicon 09` | `push` 扩容失败/`Drop` 时分别要防止什么泄漏或 double-free？ |

## 阶段 3 · 现代 Rust（Modern 01–04）

| 打勾 | 编号 | 主题 | 源码 | 演示 | 动手试一试 |
|------|------|------|------|------|------------|
| [ ] | 01 | Rust 2024 Edition | `src/modern/m01_edition_2024.rs` | `tour modern 01` | 把 `indices` 的 `+ use<>` 删掉，观察测试编译报错（E0502），再恢复 |
| [ ] | 02 | 1.85–1.100 稳定 API | `src/modern/m02_releases.rs` | `tour modern 02` | 从表里挑 3 个 API，在已有测试里替换成你的写法 |
| [ ] | 03 | async / Future 原理 | `src/modern/m03_async_future.rs` | `tour modern 03` | 给 `Countdown` 加一个 `reset()`，或给 `Join2` 写单元测试 |
| [ ] | 04 | Cargo 与工具链 | `src/modern/m04_cargo_tooling.rs` | `tour modern 04` | 跑一遍 `cargo test --features extra-section` 与 `cargo clippy --all-targets -- -D warnings` |

## 阶段 4 · 收尾自测

- [ ] `cargo fmt --all --check` 通过
- [ ] `cargo clippy --all-targets -- -D warnings` 通过
- [ ] `cargo test`、`cargo test --all-features` 全部通过
- [ ] `cargo doc --no-deps --open` 能打开并阅读自己写的文档注释
- [ ] 能不看资料回答：
  - [ ] 所有权 / 借用 / 生命周期各解决什么问题？
  - [ ] `&mut T` 与 `RefCell<&mut T>` / `Mutex<T>` 分别把借用检查移动到了哪里？
  - [ ] 一个类型满足什么条件才是 `Send` / `Sync`？`UnsafeCell` 为什么让类型变成 `!Sync`？
  - [ ] `unsafe` 的 soundness 由谁负责？`// SAFETY:` 应该写什么？
  - [ ] 2024 Edition 中 `if let` 临时值何时 drop？RPIT 的 `use<>` 解决什么问题？
  - [ ] `Future::poll` 返回 `Pending` 后，谁会再次调用它？`Pin` 为什么必需？
