//! # Modern 04 · Cargo 工程化与工具链
//!
//! 对应阅读：
//! - Cargo Book：<https://doc.rust-lang.org/cargo/>
//! - rustc Lint 配置：<https://doc.rust-lang.org/rustc/lints/configuration.html>
//! - Clippy Lint 列表：<https://rust-lang.github.io/rust-clippy/master/index.html>
//!
//! TRPL 第 14 章讲的是“Cargo 是什么”；本模块是**本工程 `Cargo.toml` 的逐项说明书**，
//! 再加上日常最常用的工程化命令和 lint/文档测试技巧。
//!
//! ## 先带走这三件事
//!
//! 1. **把项目约束写进 `Cargo.toml`**：`edition`、`rust-version`（MSRV）、`publish`、
//!    `[lints]`、`[features]` 都是给未来的你和 CI 看的。
//! 2. **feature 只做加法**：打开一个 feature 只能增加能力，不能改变既有 API 的语义；
//!    多个 feature 的组合都要能编译（`cargo test --all-features`）。
//! 3. **文档测试是 API 的合同**：`cargo test` 默认包含 `cargo test --doc`；
//!    `compile_fail` 还能把“这段代码必须编译失败”写成可回归的测试。
//!
//! ## 本工程 `Cargo.toml` 逐项说明
//!
//! | 配置 | 值 | 为什么 |
//! |------|----|--------|
//! | `edition` | `"2024"` | 使用最新语言规则（见 `modern::m01_edition_2024`） |
//! | `rust-version` | `"1.100"` | 声明 MSRV：用了 1.100 的 `!`、`Allocator`、`DropGuard` 等 |
//! | `publish = false` | 不发布 | 学习工程，防止误 `cargo publish` |
//! | `[lib] name = "rust_relearn"` | 库名用下划线 | crate 名不能带连字符；包名可以 |
//! | `[[bin]]` × 3 | `tour` / `minigrep` / `webserver` | 一个包可同时提供库与多个可执行文件 |
//! | `[lints.rust] unsafe_op_in_unsafe_fn = "deny"` | 把告警升级为错误 | 强制每个 unsafe 操作都有独立 `unsafe` 块与 SAFETY 注释 |
//! | `[features] default = []`、`extra-section = []` | 默认关闭的开关 | 演示 `cfg(feature)` 条件编译 |
//! | `[dependencies]` 空 | 零第三方依赖 | 离线可编译；标准库本身足够覆盖语言学习 |
//!
//! > Edition 2024 的包默认使用 **resolver = "3"**（MSRV 感知的依赖解析）；
//! > 本工程没有依赖，所以解析器行为只在真正引入 crate 时才会体现。
//!
//! ## 常用命令清单
//!
//! ```text
//! cargo check --all-targets                  # 快速类型检查（库 + bin + tests + examples）
//! cargo build --release                      # 优化构建
//! cargo run --bin tour -- modern 04          # 运行本模块演示
//! cargo run --example guessing_game          # 运行示例（互动猜数字）
//! cargo test                                 # 单元测试 + 集成测试 + 文档测试
//! cargo test --doc                           # 只跑文档测试（含 compile_fail）
//! cargo test --features extra-section        # 打开自定义 feature 再测一遍
//! cargo test --all-features                  # 所有 feature 组合
//! cargo test -- --nocapture                  # 不捕获 stdout，看 println 输出
//! cargo test -- --ignored                    # 额外运行 #[ignore] 的测试
//! cargo clippy --all-targets -- -D warnings  # 把 clippy 告警当错误
//! cargo fmt --all --check                    # 只检查格式不改文件
//! cargo doc --no-deps --open                 # 生成并打开文档（含私有项可加 --document-private-items）
//! cargo tree -e features                     # 查看依赖树与 feature
//! cargo fix --edition --allow-no-vcs         # 迁移 edition 前先自动修复
//! ```
//!
//! ## RustRover 使用提示
//!
//! - 用 **File → Open** 打开 `rust-relearn` 目录（不是上一级 `workspace`），等 Cargo 同步完成。
//! - 右侧 **Cargo** 工具窗口：双击任务即可运行 `test`、`run`、`doc`；也可直接点击测试函数左侧绿色箭头。
//! - 本工程在 `Cargo.toml` 里选择 **2024 edition** 与 `rust-version = 1.100` 后，
//!   若 RustRover 提示工具链不匹配，到 **Settings → Rust → Toolchain** 选择本机 1.100 稳定版。
//! - 阅读顺序建议：左侧项目视图展开 `src/trpl`、`src/nomicon`、`src/modern`；
//!   在编辑器按 `Ctrl+Shift+N`（Windows）快速打开文件，按 `Ctrl+B` 跳转定义，
//!   `Alt+F1` → *External Documentation* 跳到官方文档。
//! - 文档注释里的 `rust` 代码块带可运行小图标；`compile_fail` 示例不会在 IDE 里报红，
//!   因为 rustdoc 只把它们当作文本检查。
//! - 改完代码后运行 **Cargo → clippy** 与 **Cargo → fmt**，保持零告警。
//!
//! ## 文档测试（doctest）的五种写法
//!
//! 下面用几个真实的函数/示例演示 `rust`、`no_run`、`should_panic`、`compile_fail`、`text`
//! 以及隐藏行 `#`。`cargo test --doc` 会逐个执行它们。
//!
//! ### 普通文档测试（编译 + 运行）
//!
//! ```
//! use rust_relearn::modern::m04_cargo_tooling::{package_name, package_version};
//! assert_eq!(package_name(), "rust-relearn");
//! assert!(package_version().starts_with("0.1."));
//! ```
//!
//! ### `no_run`：只编译，不运行（适合演示可能读写文件/网络的代码）
//!
//! ```no_run
//! let _descriptor = std::fs::File::open("never-opened-at-test-time.txt");
//! ```
//!
//! ### `should_panic`：必须 panic 才算通过
//!
//! ```should_panic
//! let _ = u8::MAX.strict_add(1); // 必然溢出 panic
//! ```
//!
//! ### `compile_fail,E0382`：必须编译失败，并且错误码匹配
//!
//! ```compile_fail,E0382
//! let text = String::from("ownership");
//! let moved = text;
//! println!("{text}"); // E0382: borrow of moved value
//! # let _ = moved;
//! ```
//!
//! ### `text`：仅高亮、不参与编译
//!
//! ```text
//! $ cargo test
//! $ cargo clippy --all-targets -- -D warnings
//! ```
//!
//! 隐藏行的用途：让文档上只展示重点，而测试里仍补全 `use`/变量绑定，例如上面 `# let _ = moved;`。
//!
//! ## 运行
//!
//! ```text
//! cargo run --bin tour -- modern 04
//! cargo test modern::m04_cargo_tooling
//! ```

/// 包名（来自 `Cargo.toml` 的 `[package] name`）。
pub fn package_name() -> &'static str {
    env!("CARGO_PKG_NAME")
}

/// 包版本（来自 `Cargo.toml` 的 `[package] version`）。
pub fn package_version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

/// 声明的最低支持 Rust 版本（来自 `Cargo.toml` 的 `rust-version`）。
///
/// `env!` 在编译期取值：变量不存在会直接编译失败，适合“必须有值”的元数据；
/// 可有可无的才用 `option_env!`。
pub fn rust_version() -> &'static str {
    env!("CARGO_PKG_RUST_VERSION")
}

/// 当前随附的 `Cargo.toml` 所在目录（编译期绝对路径）。
pub fn manifest_dir() -> &'static str {
    env!("CARGO_MANIFEST_DIR")
}

/// 当前是否为 dev profile（`debug_assertions` 打开；`cargo test`/`cargo run` 默认是）。
///
/// release profile 下 `debug_assertions` 关闭；可以借此写只在调试构建生效的自检。
pub fn is_debug_build() -> bool {
    cfg!(debug_assertions)
}

/// 自定义 feature `extra-section` 是否启用（用 `cfg!` 在运行期拿 bool）。
pub fn extra_section_enabled() -> bool {
    cfg!(feature = "extra-section")
}

/// 只有在 `--features extra-section` 时才编译进来的函数。
///
/// 用 `#[cfg(feature = ...)]` 条件编译，关闭 feature 时调用方必须同样加 `cfg`。
#[cfg(feature = "extra-section")]
pub fn extra_section_chapter() -> &'static str {
    "附录：用 Miri / Loom / cargo-semver-checks 深入验证 unsafe 与兼容性"
}

/// 不受 feature 影响的说明文本：演示“默认关闭也能给出可读提示”。
pub fn extra_section_status() -> &'static str {
    #[cfg(feature = "extra-section")]
    {
        extra_section_chapter()
    }
    #[cfg(not(feature = "extra-section"))]
    {
        "extra-section 未启用；运行 cargo run --bin tour -- modern 04 --features extra-section 查看"
    }
}

/// `#[expect]` 属性（1.81 稳定）：明确告诉编译器“这里预期会触发这个 lint”。
///
/// 如果哪天代码改动后 lint 不再触发，编译器会反过来警告
/// `unfulfilled_lint_expectations`，避免过期的 allow 长期留在代码里。
pub fn expect_attribute_demo() -> usize {
    #[expect(
        unused_variables,
        reason = "演示 #[expect]：故意留下一个不用的变量，且说明原因"
    )]
    let reminder = 42;
    vec![1, 2, 3].len()
}

/// 建议亲手敲一遍的工程化练习。
pub fn roadmap() -> [&'static str; 8] {
    [
        "cargo check --all-targets：确认库、bin、测试、示例都参与检查",
        "cargo test --doc：观察 compile_fail 示例如何被 rustdoc 验证",
        "cargo test --features extra-section：确认打开 feature 后测试仍全绿",
        "cargo clippy --all-targets -- -D warnings：把告警当错误整改",
        "cargo fmt --all --check：检查格式，再运行 cargo fmt --all 自动修复",
        "cargo doc --no-deps --open：在浏览器里查看自己的文档注释与链接",
        "cargo build --release：对比 dev 与 release 的编译时间/运行输出差异",
        "cargo test -- --ignored：运行带 #[ignore] 的慢测试或演示测试",
    ]
}

/// 运行入口。
pub fn demo() {
    println!(
        "-- package = {} v{}，MSRV = {}",
        package_name(),
        package_version(),
        rust_version()
    );
    println!("-- manifest dir = {}", manifest_dir());
    println!("-- debug_assertions = {}", is_debug_build());
    println!("-- extra-section enabled = {}", extra_section_enabled());
    println!("-- extra-section status = {}", extra_section_status());
    println!("-- #[expect] demo = {} 个元素", expect_attribute_demo());
    for (index, step) in roadmap().iter().enumerate() {
        println!("-- 练习 {}：{step}", index + 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cargo_metadata_is_visible_at_compile_time() {
        assert_eq!(package_name(), "rust-relearn");
        assert_eq!(package_version(), "0.1.0");
        assert_eq!(rust_version(), "1.100");
        assert!(manifest_dir().ends_with("rust-relearn"));
    }

    #[test]
    fn dev_profile_enables_debug_assertions() {
        // cargo test 默认在 dev profile 下运行。
        assert!(is_debug_build());
    }

    #[test]
    fn feature_flag_switches_status_text() {
        if cfg!(feature = "extra-section") {
            assert!(extra_section_enabled());
            assert!(extra_section_status().contains("附录"));
        } else {
            assert!(!extra_section_enabled());
            assert!(extra_section_status().contains("未启用"));
        }
    }

    #[test]
    fn expect_attribute_demo_returns_len() {
        assert_eq!(expect_attribute_demo(), 3);
    }

    #[test]
    fn roadmap_has_no_empty_steps() {
        assert_eq!(roadmap().len(), 8);
        assert!(roadmap().iter().all(|step| !step.is_empty()));
    }

    #[test]
    #[ignore = "演示：普通 cargo test 跳过，cargo test -- --ignored 才运行"]
    fn ignored_by_default() {
        assert_eq!(2 + 2, 4);
    }
}
