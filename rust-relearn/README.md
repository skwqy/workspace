# rust-relearn · 对照 TRPL 与 Rustonomicon 的 Rust 重学工程

这是一个**对照式学习工程**：按你给的阅读顺序

1. 《Rust 程序设计语言》中文版（TRPL）：<https://kaisery.github.io/trpl-zh-cn/title-page.html>
2. Rustonomicon（中文镜像）：<https://nomicon.purewhite.io/>

把每一章 / 每个主题做成**可运行、可测试、带详细中文注释**的模块；再补上第三个部分，把知识更新到 **Rust 2024 Edition + Rust 1.85–1.100**。

- 工具链基线：**rustc / cargo 1.100.1**，`edition = "2024"`，`rust-version = "1.100"`
- **零第三方依赖**：只用标准库，离线可编译；不需要异步运行时、序列化库等额外 crate
- 面向 **RustRover** 阅读：模块文档注释、`compile_fail` 文档测试、Clippy / rustfmt 零告警、测试函数旁绿色运行按钮

> 配套检查清单：[`docs/reading-checklist.md`](docs/reading-checklist.md)（可逐项打勾，按顺序对应文章链接、源码入口、命令）。

---

## 1. 三分钟上手

```bash
cd D:\code\workspace\rust-relearn

cargo test                                  # 全部单元测试 + 集成测试 + 文档测试
cargo run --bin tour -- list                # 列出全部学习条目
cargo run --bin tour -- 04                  # 运行 TRPL 第 4 章演示
cargo run --bin tour -- nomicon 03          # 运行 Nomicon 专题 03
cargo run --bin tour -- modern 02           # 运行「1.85–1.100 新 API」演示
cargo run --bin tour -- all                 # 全部演示依次运行（约 1 分钟内）
```

`cargo run --bin tour -- <参数>` 中第一个 `--` 是 Cargo 的分隔符：它把后面的参数原样传给 `tour` 程序。

其他可执行目标：

```bash
cargo run --bin minigrep -- --help                      # TRPL 第 12 章：迷你 grep
cargo run --bin minigrep -- "the" README.md -i          # 忽略大小写搜索 README.md
cargo run --bin webserver -- 127.0.0.1:7878             # TRPL 第 20 章：多线程 Web 服务器（Ctrl+C 退出）
cargo run --example guessing_game                        # TRPL 第 2 章：互动猜数字
```

---

## 2. 推荐学习流程（每一章都按这四步）

1. **读文章**：打开对应在线章节（见下面各表「阅读链接」列）。
2. **看模块顶部文档**：在 RustRover 打开对应 `.rs` 文件，`//!` 文档写了「先带走这三件事 / 代码地图 / 常见坑 / 运行方式」。
3. **跑演示并读代码**：`cargo run --bin tour -- <编号>` 看输出，再逐段对照源码注释。
4. **改一改、跑一跑**：改输入或断言 → `cargo test <模块路径>`；故意写错一处 → 看编译器错误 → 用 `cargo test --doc` 验证文档里的 `compile_fail` 示例。

> 只读不跑，记忆保持率很低；本工程每个结论都能在测试里找到对应断言或 `compile_fail` 示例。

---

## 3. 第一部分：TRPL 对照表（第 1–20 章）

源码在 `src/trpl/`；第 12 章在 `src/minigrep.rs`（库）+ `src/bin/minigrep.rs`（入口）；第 20 章在 `src/web_server.rs` + `src/bin/webserver.rs`。

| 章 | 主题 | 阅读链接 | 源码入口 | 运行命令 |
|----|------|----------|----------|----------|
| 1 | 入门与 Cargo | [ch01-00](https://kaisery.github.io/trpl-zh-cn/ch01-00-getting-started.html) | 根目录 `Cargo.toml`、`README.md`、`src/bin/tour.rs` | `cargo run --bin tour -- help` |
| 2 | 猜数字游戏 | [ch02-00](https://kaisery.github.io/trpl-zh-cn/ch02-00-guessing-game-tutorial.html) | `src/trpl/ch02_guessing_game.rs`、`examples/guessing_game.rs` | `tour 02` / `--example guessing_game` |
| 3 | 常见编程概念 | [ch03-00](https://kaisery.github.io/trpl-zh-cn/ch03-00-common-programming-concepts.html) | `src/trpl/ch03_basics.rs` | `tour 03` |
| 4 | 认识所有权 | [ch04-00](https://kaisery.github.io/trpl-zh-cn/ch04-00-understanding-ownership.html) | `src/trpl/ch04_ownership.rs` | `tour 04` |
| 5 | 使用结构体 | [ch05-00](https://kaisery.github.io/trpl-zh-cn/ch05-00-structs.html) | `src/trpl/ch05_structs.rs` | `tour 05` |
| 6 | 枚举与模式匹配 | [ch06-00](https://kaisery.github.io/trpl-zh-cn/ch06-00-enums.html) | `src/trpl/ch06_enums.rs` | `tour 06` |
| 7 | 包、crate 与模块 | [ch07-00](https://kaisery.github.io/trpl-zh-cn/ch07-00-managing-growing-projects-with-packages-crates-and-modules.html) | `src/trpl/ch07_modules.rs` | `tour 07` |
| 8 | 常见集合 | [ch08-00](https://kaisery.github.io/trpl-zh-cn/ch08-00-common-collections.html) | `src/trpl/ch08_collections.rs` | `tour 08` |
| 9 | 错误处理 | [ch09-00](https://kaisery.github.io/trpl-zh-cn/ch09-00-error-handling.html) | `src/trpl/ch09_errors.rs` | `tour 09` |
| 10 | 泛型、trait 与生命周期 | [ch10-00](https://kaisery.github.io/trpl-zh-cn/ch10-00-generics.html) | `src/trpl/ch10_generics_traits.rs` | `tour 10` |
| 11 | 编写自动化测试 | [ch11-00](https://kaisery.github.io/trpl-zh-cn/ch11-00-testing-software.html) | `src/trpl/ch11_testing.rs` | `tour 11` |
| 12 | I/O 项目：`minigrep` | [ch12-00](https://kaisery.github.io/trpl-zh-cn/ch12-00-an-io-project.html) | `src/minigrep.rs`、`src/bin/minigrep.rs` | `tour 12` / `cargo run --bin minigrep -- ...` |
| 13 | 闭包与迭代器 | [ch13-00](https://kaisery.github.io/trpl-zh-cn/ch13-00-functional-features.html) | `src/trpl/ch13_closures_iterators.rs` | `tour 13` |
| 14 | Cargo 与 crates.io | [ch14-00](https://kaisery.github.io/trpl-zh-cn/ch14-00-more-about-cargo.html) | `src/trpl/ch14_cargo.rs` | `tour 14` |
| 15 | 智能指针 | [ch15-00](https://kaisery.github.io/trpl-zh-cn/ch15-00-smart-pointers.html) | `src/trpl/ch15_smart_pointers.rs` | `tour 15` |
| 16 | 无畏并发 | [ch16-00](https://kaisery.github.io/trpl-zh-cn/ch16-00-concurrency.html) | `src/trpl/ch16_concurrency.rs` | `tour 16` |
| 17 | 面向对象特性 | [ch17-00](https://kaisery.github.io/trpl-zh-cn/ch17-00-oop.html) | `src/trpl/ch17_oop.rs` | `tour 17` |
| 18 | 模式与匹配 | [ch18-00](https://kaisery.github.io/trpl-zh-cn/ch18-00-patterns.html) | `src/trpl/ch18_patterns.rs` | `tour 18` |
| 19 | 高级特性 | [ch19-00](https://kaisery.github.io/trpl-zh-cn/ch19-00-advanced-features.html) | `src/trpl/ch19_advanced.rs` | `tour 19` |
| 20 | 最终项目：Web 服务器 | [ch20-00](https://kaisery.github.io/trpl-zh-cn/ch20-00-final-project-a-web-server.html) | `src/web_server.rs`、`src/bin/webserver.rs` | `tour 20` / `cargo run --bin webserver` |

说明：

- `tour 04` 是 `cargo run --bin tour -- 04` 的简写；`src/trpl/mod.rs` 里 `CHAPTERS` 表就是目录。
- 第 1 章没有单独演示模块：它对应工程本身（`Cargo.toml`、库 + 多个 bin、README）。
- 文档测试对照：第 4、15、17、19 章在模块文档里用 `compile_fail` 展示经典借用/生命周期/`unsafe` 错误，`cargo test --doc` 会逐个验证它们确实编译失败。

---

## 4. 第二部分：Rustonomicon 对照表（`src/nomicon/`）

对应阅读：<https://nomicon.purewhite.io/>（英文原版：<https://doc.rust-lang.org/nomicon/>）。建议读完 TRPL 第 15–19 章后再读。

| 编号 | Nomicon 主题 | 中文/英文关键词 | 源码入口 | 运行 |
|------|--------------|-----------------|----------|------|
| 01 | Meet Safe and Unsafe | 安全边界、`unsafe` 契约、`split_at_mut` 手写版 | `src/nomicon/n01_safety.rs` | `tour nomicon 01` |
| 02 | Data Layout | `repr(C/transparent/packed/u8)`、`offset_of!`、`Layout` | `src/nomicon/n02_layout.rs` | `tour nomicon 02` |
| 03 | Ownership and Lifetimes | 生命周期、HRTB、`PhantomData`、协变/逆变/不变 | `src/nomicon/n03_lifetimes.rs` | `tour nomicon 03` |
| 04 | Type Conversions | `From`/`Into`/`TryFrom`、`as` 转换、`Deref` 强制转换、`transmute` | `src/nomicon/n04_conversions.rs` | `tour nomicon 04` |
| 05 | Uninitialized Memory | `MaybeUninit`、`assume_init`、`spare_capacity_mut` | `src/nomicon/n05_uninit.rs` | `tour nomicon 05` |
| 06 | Drop、异常安全与泄漏 | drop 顺序、`catch_unwind`、`DropGuard`/scope guard、`Rc` 循环泄漏 | `src/nomicon/n06_drop_unwind.rs` | `tour nomicon 06` |
| 07 | FFI | `unsafe extern "C"`、`CString`/`CStr`、`#[unsafe(no_mangle)]`、跨 FFI 捕获 panic | `src/nomicon/n07_ffi.rs` | `tour nomicon 07` |
| 08 | Concurrency | `UnsafeCell`、`SpinLock`、原子内存序、`Send`/`Sync` | `src/nomicon/n08_concurrency.rs` | `tour nomicon 08` |
| 09 | Implementing `Vec` | 手写 `MiniVec<T>`：`NonNull`、`alloc`/`realloc`/`dealloc`、ZST、panic 安全 | `src/nomicon/n09_minivec.rs` | `tour nomicon 09` |

本工程的 `Cargo.toml` 设置了：

```toml
[lints.rust]
unsafe_op_in_unsafe_fn = "deny"
```

所以每个 `unsafe fn` 内部的 unsafe 操作都必须单独写 `unsafe { ... }` 和 `// SAFETY:` 论证——这正是 Nomicon 要求的写法，也被编译器强制检查。

> 提醒：示例的 soundness 不能只靠单元测试证明。真实 `unsafe` 项目还应配合 Miri、sanitizer、并发场景的 Loom、fuzz 与严格代码审查。

---

## 5. 第三部分：现代 Rust（2024 Edition + 1.85–1.100，`src/modern/`）

| 编号 | 专题 | 源码入口 | 运行 | 你会看到什么 |
|------|------|----------|------|--------------|
| 01 | Rust 2024 Edition 迁移对照 | `src/modern/m01_edition_2024.rs` | `tour modern 01` | 临时值作用域（`if let` / 块尾表达式）、match ergonomics 收紧、RPIT `+ use<>`、`unsafe extern`、`&raw const/mut`、`gen` 保留字、`if let` 链 |
| 02 | Rust 1.85–1.100 稳定 API 巡礼 | `src/modern/m02_releases.rs` | `tour modern 02` | 每个版本挑出最常用的稳定 API，40+ 个小函数逐个演示并断言 |
| 03 | async / Future 原理 | `src/modern/m03_async_future.rs` | `tour modern 03` | 手写 `Future` 状态机、最小 `block_on`、`Wake` 计数、`Join2` 结构固定（`Pin`）、async 闭包、trait 中的 async fn |
| 04 | Cargo 与工具链 | `src/modern/m04_cargo_tooling.rs` | `tour modern 04` | 本工程 `Cargo.toml` 逐项说明、profile/lints/features、doctest 五种写法（含 `compile_fail`）、常用命令、RustRover 技巧 |

### 1.85 → 1.100 新内容速查（详细示例见 `m02_releases.rs`）

| 版本 | 稳定项（本工程实际使用并测试） |
|------|--------------------------------|
| 1.85 | `Waker::noop()`、async 闭包（`async \|x\| ...`） |
| 1.86 | `slice::get_disjoint_mut`、`HashMap::get_disjoint_mut`、`f32/f64::next_up/next_down`、`Vec::pop_if` |
| 1.87 | `Vec::extract_if`、`io::pipe`、`Box::<MaybeUninit<T>>::write` |
| 1.88 | `HashMap::extract_if`、`if let` 链（仅 2024 Edition） |
| 1.89 | `Result::flatten`、`File::lock/try_lock/unlock` |
| 1.91 | `BTreeMap::extract_if`、整数 `strict_*` 运算、`Duration::from_mins/from_hours` |
| 1.92 | `Box/Rc/Arc::new_zeroed`、`RwLockWriteGuard::downgrade` |
| 1.93 | `Vec::into_raw_parts` / `String::into_raw_parts`、`std::fmt::from_fn` |
| 1.94 | 数组 `array_windows::<N>()`、`LazyLock::get/get_mut/force_mut` |
| 1.95 | `Atomic*::update`、`Vec::push_mut/insert_mut`、`MaybeUninit` 数组与 `MaybeUninit<[T; N]>` 互转、`cfg_select!` |
| 1.96 | `assert_matches!`（`use std::assert_matches;`） |
| 1.97 | 整数 `bit_width/highest_one/lowest_one/isolate_highest_one/isolate_lowest_one` |
| 1.98 | `NumBuffer` + `format_into`、`str::substr_range`、浮点 `algebraic_*`、`String::from_utf16le/from_utf16be`、`strip_circumfix` |
| 1.99 | `Vec::into_parts/from_parts`、`Box::into_non_null/from_non_null`、`Layout::for_value_raw`、`size_of_val_raw` |
| 1.100 | `!` never 类型、`Allocator` + `Vec::new_in` / `Box::new_in`、`DropGuard`、`conjure_zst`、`Box/Rc/Arc::map`、`Box::take`、`bool::toggle`、`Vec::from_fn` |

> 每个条目都在源码注释中标注了稳定版本；想核对“某函数到底哪一版能用”，可看标准库文档右上角的 “since” 或 `rust-src` 里的 `#[stable(feature = ..., since = "1.x.0")]`。

---

## 6. 工程结构

```text
rust-relearn/
├─ Cargo.toml                  # 包元数据、3 个 bin、lints、feature
├─ README.md                   # 本文件
├─ docs/reading-checklist.md   # 可逐项打勾的学习清单
├─ src/
│  ├─ lib.rs                   # 库入口：pub mod minigrep/modern/nomicon/trpl/web_server
│  ├─ trpl/                    # TRPL 第 2–20 章对照代码（第 12/20 章在下面两个模块）
│  │  ├─ mod.rs                # CHAPTERS 目录表 + run_chapter
│  │  ├─ ch02_guessing_game.rs
│  │  ├─ ...                   # ch03 ... ch19
│  ├─ minigrep.rs              # 第 12 章：可测试的搜索库 + demo
│  ├─ web_server.rs            # 第 20 章：线程池 Web 服务器 + demo + 测试
│  ├─ nomicon/                 # Nomicon 01–09 专题
│  │  ├─ mod.rs                # TOPICS 目录表 + run_topic
│  │  └─ n01_safety.rs ... n09_minivec.rs
│  ├─ modern/                  # 2024 Edition、1.85–1.100、async、Cargo
│  │  ├─ mod.rs                # TOPICS 目录表 + run_topic
│  │  └─ m01_edition_2024.rs ... m04_cargo_tooling.rs
│  └─ bin/
│     ├─ tour.rs               # 学习演示调度器（本工程的主入口）
│     ├─ minigrep.rs           # 命令行入口：参数、IGNORE_CASE、退出码
│     └─ webserver.rs          # 命令行入口：地址、--help
├─ examples/
│  └─ guessing_game.rs         # 互动版猜数字
└─ tests/
   └─ learning_path.rs         # 从外部视角验证目录完整性与公开 API
```

---

## 7. 用 RustRover 阅读本项目

1. **打开正确的目录**：`File → Open` 选择 `D:\code\workspace\rust-relearn`（不要打开上一级的 `workspace`，否则 Cargo 项目不会被识别）。
2. **确认工具链**：等待底部 Cargo 同步完成。若提示工具链不匹配：
   `Settings → Rust → Toolchain` 选择 `stable-x86_64-pc-windows-msvc`（1.100.1）。
   本工程零第三方依赖，无需联网下载 crate。
3. **右侧 Cargo 工具窗口**：
   - 可展开 `rust-relearn` 查看 targets：`tour`、`minigrep`、`webserver`、`guessing_game`、测试；
   - 双击 `test` / `doc` / `run` 任务即可执行；
   - 在 **Features** 区域勾选 `extra-section`，可看到 `#[cfg(feature = "extra-section")]` 的代码由灰变亮。
4. **在编辑器里运行 / 调试**：
   - 测试函数左侧绿色 ▶ 可直接运行或调试；
   - 调试 `tour`：打开 `src/bin/tour.rs` 的 `main`，在 Run Configuration 的 Program arguments 填 `modern 02`（或 `04`、`nomicon 03`、`all`），在任意 `demo()` 内下断点；
   - 调试 `webserver` 同理，参数填 `127.0.0.1:7878`。
5. **读文档注释**：
   - 悬停或 `Ctrl+Q` 查看 Quick Documentation；
   - 每个章节文件顶部（`//!`）是导读：先看它，再看代码；
   - `cargo doc --no-deps --open` 可在浏览器中查看完整渲染文档（`cargo doc --document-private-items` 包含私有项）。
6. **读代码常用快捷键**（Windows 键位）：
   - `Ctrl+Shift+N`：按文件名快速打开；
   - `Ctrl+B`：跳转定义；`Ctrl+Alt+B`：跳转实现；
   - `Alt+F1` → External Documentation：打开标准库条目文档；
   - `Ctrl+F12`：当前文件结构（函数列表）；`Alt+7`：Structure 面板；
   - `Shift+F6`：重命名符号（安全重构）；`Ctrl+Alt+L`：格式化文件。
7. **静态检查与格式**：
   - 终端执行 `cargo clippy --all-targets -- -D warnings` 与 `cargo fmt --all --check`；
   - 可在 `Settings → Rust → Rustfmt` / 插件设置中开启保存时自动格式化；
   - 工程内 `#[allow(...)]` 都附有注释说明为什么保留（多为教学演示对照）。
8. **看 `compile_fail` 文档测试**：例如 `src/trpl/ch04_ownership.rs`、`src/modern/m01_edition_2024.rs` 顶部的 `//!` 代码块。IDE 只把它们当注释；`cargo test --doc` 会实际编译并确认它们**必须编译失败**。想体验报错，可以把其中一段复制到 `main` 或测试里再编译。

---

## 8. 验证与常见问题

### 首次交付时已通过的检查

```bash
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test                       # 默认 feature
cargo test --features extra-section
cargo test --all-features
cargo run --bin tour -- all      # 全部章节演示（含被 catch_unwind 接住的故意 panic 输出）
cargo build --release
```

> `cargo test` 包含：库单元测试（201 个，其中 1 个 `#[ignore]` 演示测试可用 `cargo test -- --ignored` 运行）、集成测试 `tests/learning_path.rs`（7 个）、文档测试 27 个（其中 21 个 `compile_fail`、1 个 `no_run`、1 个 `should_panic` 教学示例）。

### FAQ

**Q：为什么 `rust-version = "1.100"`？可以用更老的 Rust 吗？**
A：`m02_releases.rs` 实际使用了 1.100 稳定的 `!`、`Allocator`、`DropGuard`、`Box::map` 等；更老的编译器会在这些地方报错。想体验“版本差异”，可临时把 `rust-version` 改小并观察编译错误（学习完记得改回来）。

**Q：为什么 `tour` 要写成 `cargo run --bin tour -- 04`，中间有两个 `--`？**
A：Cargo 需要第一个 `--` 来区分“cargo 自己的参数”和“传给程序的参数”。也可以先 `cargo build` 再运行 `target\debug\tour.exe 04`。

**Q：`tour` 里出现 `thread 'main' panicked`，是程序坏了吗？**
A：不是。`nomicon::n06_drop_unwind::demo` 与 `n07_ffi::demo` 会**故意**在 `catch_unwind` 内触发 panic，用来演示栈展开时的 Drop 与 FFI 边界捕获；演示本身仍以退出码 0 正常结束。

**Q：为什么全部代码放在一个 package 里，而不是每章一个 crate？**
A：一个 package 里用 `lib` + 多个 `bin` + 模块目录，能共享 `crate` 内的测试、统一 `cargo test`，也方便互相引用（例如 `tour` 调用三个模块目录）。真实项目应按边界拆 workspace / crate，见 `modern::m04_cargo_tooling` 的说明。

**Q：怎么打开 `extra-section` 演示？**
A：`cargo run --bin tour --features extra-section -- modern 04`，或 `cargo test --features extra-section`。注意 Cargo 的 `--features` 要放在 `--` 之前。

**Q：`target/`、`.idea/` 需要提交吗？**
A：不需要，工作区根目录 `.gitignore` 已忽略 `target/`、`.idea/`、`*.iml`。

**Q：为什么 `substr_range` 对字面量返回 `None`？`highest_one` 返回 `Option`？**
A：它们正是 `m02_releases.rs` 里特别注释的易错点：`substr_range` 用指针算术判断子串是否借自原字符串（不是搜索，搜索用 `find`）；`highest_one` / `lowest_one` 返回的是位**下标**的 `Option<u32>`（0 没有 1 位，所以是 `None`），`isolate_*` 返回的是权值。
