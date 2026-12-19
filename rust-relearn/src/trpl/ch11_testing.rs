//! # TRPL 第 11 章 · 编写自动化测试
//!
//! **对应阅读**：[编写自动化测试](https://kaisery.github.io/trpl-zh-cn/ch11-00-testing.html)
//!
//! ## 先带走这三件事
//!
//! 1. `#[test]` 函数用 `assert!` / `assert_eq!` / `assert_ne!` 断言；失败时测试线程 panic，测试报告里显示原因。
//! 2. 单元测试放在源码的 `#[cfg(test)] mod tests` 里，**可以访问私有项**；集成测试在 `tests/` 目录，只能通过公开 API。
//! 3. `#[should_panic(expected = "...")]` 断言 panic；测试返回 `Result<(), E>` 也可以用 `?`，但不能再加 `should_panic`。
//!
//! ## 跑测试
//!
//! - 全部：`cargo test`
//! - 只看本章：`cargo test trpl::ch11_testing`
//! - 文档测试：`cargo test --doc`（本工程还有故意 `compile_fail` 的文档测试）
//! - 显示打印输出：`cargo test trpl::ch11_testing -- --nocapture`
//! - 只跑名字里含 `panic` 的：`cargo test panic`
//!
//! ## 文档测试示例
//!
//! 下面这段文档里的代码会被 `cargo test --doc` 实际编译运行：
//!
//! ```
//! use rust_relearn::trpl::ch11_testing::add_two;
//! assert_eq!(add_two(2), 4);
//! ```

/// 一个被测函数：加二。
pub fn add_two(value: i32) -> i32 {
    value + 2
}

/// 带输入校验的区间类型：构造时 panic（用于演示 `should_panic` 测试）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bounded {
    value: i32,
    max: i32,
}

impl Bounded {
    /// 创建一个 `0..=max` 的数，越界直接 panic（调用方违反了契约）。
    ///
    /// # Panics
    ///
    /// `value < 0` 或 `value > max` 时 panic。
    pub fn new(value: i32, max: i32) -> Self {
        assert!(max > 0, "max 必须为正数");
        assert!((0..=max).contains(&value), "value={value} 超出 0..={max}");
        Self { value, max }
    }

    /// 当前值。
    pub fn value(&self) -> i32 {
        self.value
    }

    /// 上限。
    pub fn max(&self) -> i32 {
        self.max
    }
}

/// 私有辅助函数：单元测试可以测试它，但集成测试看不到。
fn normalize_whitespace(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// 演示：打印测试建议，并做几个运行时断言（真正的测试形式见下方 `mod tests`）。
pub fn demo() {
    assert_eq!(add_two(40), 42);
    assert_eq!(normalize_whitespace("  a   b \n c "), "a b c");
    let b = Bounded::new(3, 10);
    println!("[ch11] demo 断言通过：add_two(40)=42，Bounded={b:?}");
    println!("[ch11] 请在终端运行：cargo test trpl::ch11_testing -- --nocapture");
}

#[cfg(test)]
mod tests {
    use super::*;

    // 测试辅助函数：不以 #[test] 标注，不会单独出现在测试列表里。
    fn sample_bounded() -> Bounded {
        Bounded::new(5, 10)
    }

    #[test]
    fn add_two_adds_two() {
        assert_eq!(add_two(2), 4);
        assert_eq!(add_two(-2), 0);
        assert_ne!(add_two(0), 0);
    }

    #[test]
    fn assertions_can_take_custom_messages() {
        let result = add_two(3);
        assert_eq!(result, 5, "add_two(3) 应该是 5，实际是 {result}");
    }

    #[test]
    fn unit_tests_can_access_private_items() {
        assert_eq!(normalize_whitespace("  hello \t world  "), "hello world");
        assert_eq!(normalize_whitespace(""), "");
    }

    #[test]
    fn returns_result_allows_question_mark() -> Result<(), String> {
        let parsed: i32 = "42".parse().map_err(|err| format!("解析失败：{err}"))?;
        if parsed == 42 {
            Ok(())
        } else {
            Err(format!("期望 42，实际 {parsed}"))
        }
    }

    #[test]
    #[should_panic(expected = "超出 0..=10")]
    fn out_of_range_panics_with_message() {
        let _ = Bounded::new(11, 10);
    }

    #[test]
    #[should_panic(expected = "max 必须为正数")]
    fn zero_max_panics() {
        let _ = Bounded::new(0, 0);
    }

    #[test]
    fn sample_helper_and_getters() {
        let b = sample_bounded();
        assert_eq!(b.value(), 5);
        assert_eq!(b.max(), 10);
    }
}
