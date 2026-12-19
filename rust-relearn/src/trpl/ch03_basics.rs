//! # TRPL 第 3 章 · 常见编程概念
//!
//! **对应阅读**：[常见编程概念](https://kaisery.github.io/trpl-zh-cn/ch03-00-common-programming-concepts.html)
//!
//! ## 先带走这三件事
//!
//! 1. **变量默认不可变**；`mut` 是显式声明可变，`let x = ...; let x = ...;` 是**遮蔽**（shadowing，可换类型）。
//! 2. **整数溢出**：debug 构建默认 panic，release 默认按补码回绕；需要确定语义时用
//!    `checked_*` / `wrapping_*` / `saturating_*` / `overflowing_*`（以及 1.91+ 的 `strict_*`）。
//! 3. **函数体最后一个不带分号的表达式是返回值**；`if` / `match` / 块都是表达式。
//!
//! ## 代码地图
//!
//! - 标量：`i8..i128`、`isize/usize`（指针宽度）、`f32/f64`、`bool`、`char`（Unicode 标量值，4 字节）。
//! - 复合：元组 `(T_1, ..., T_n)` 可不同类型；数组 `[T; N]` 长度是类型的一部分，越界索引会 panic。
//! - [`MAX_POINTS`]：`const` 常量，编译期求值、无固定内存地址。
//! - [`temperature_conversion`]、[`fibonacci`]、[`collatz_steps`]、[`sum_even_upto`]：函数、控制流、循环。
//! - [`overflow_examples`]：四种显式溢出策略的对照。
//!
//! ## 常见坑
//!
//! - 整数类型不匹配**不会隐式转换**：`1u32 + 2u64` 编译失败，要显式 `as` 或统一类型。
//! - `let _ = value;` 会立刻丢弃 `value`；`let _x = value;` 才绑定到作用域末尾（第 15 章 Drop 再细讲）。
//! - `for i in 0..n` 的 `i` 是 `usize` 只有在 `n` 是 `usize` 时才成立；和 `u32` 混用常常报 E0308。
//!
//! ## 运行
//!
//! `cargo run --bin tour -- 03`；测试：`cargo test trpl::ch03_basics`

/// 常量：`const` 必须标注类型，编译期展开，不占用运行时静态内存。
pub const MAX_POINTS: u32 = 100_000;

/// 摄氏温度同时换算成华氏与开尔文。
pub fn temperature_conversion(celsius: f64) -> (f64, f64) {
    let fahrenheit = celsius * 9.0 / 5.0 + 32.0;
    let kelvin = celsius + 273.15;
    (fahrenheit, kelvin)
}

/// 第 `n` 个斐波那契数（`fib(0) = 0`，`fib(1) = 1`）；用迭代而不是递归，避免指数级重复计算。
pub fn fibonacci(n: u32) -> u64 {
    let mut a = 0u64;
    let mut b = 1u64;
    for _ in 0..n {
        let next = a + b;
        a = b;
        b = next;
    }
    a
}

/// 返回 `n` 的 Collatz 步数；`n == 0` 没有定义，返回 `None`。
///
/// 这展示 `while` + `Option`：不是所有输入都有合法结果，用类型把“可能没有”写出来。
// 这里保留 `n % 2 == 0` 以配合 TRPL 第 3 章讲取余运算；新标准库也可写 `n.is_multiple_of(2)`。
#[allow(clippy::manual_is_multiple_of)]
pub fn collatz_steps(mut n: u64) -> Option<u32> {
    if n == 0 {
        return None;
    }
    let mut steps = 0;
    while n != 1 {
        n = if n % 2 == 0 { n / 2 } else { 3 * n + 1 };
        steps += 1;
    }
    Some(steps)
}

/// 用 `if` 表达式分类数字（注意 `if` 各分支必须返回同一类型）。
pub fn classify_number(n: i32) -> &'static str {
    if n < 0 {
        "negative"
    } else if n == 0 {
        "zero"
    } else if n % 2 == 0 {
        "positive even"
    } else {
        "positive odd"
    }
}

/// 求 `0..=limit` 中所有偶数的和（`for` 版本）。
pub fn sum_even_upto(limit: u32) -> u32 {
    let mut sum = 0;
    for n in 0..=limit {
        if n % 2 == 0 {
            sum += n;
        }
    }
    sum
}

/// 用 `loop` + `break value` 倒计时，返回从 `n` 到 1 的列表。
pub fn countdown(n: u32) -> Vec<u32> {
    let mut out = Vec::new();
    let mut current = n;
    if current == 0 {
        return out;
    }
    loop {
        out.push(current);
        if current == 1 {
            break out; // break 也可以带一个值，作为整个 loop 表达式的结果
        }
        current -= 1;
    }
}

/// 四种确定性的整数溢出策略（以 `u8` 为例）。
#[derive(Debug, PartialEq, Eq)]
pub struct OverflowExamples {
    /// `250u8.checked_add(10)`：溢出时返回 `None`。
    pub checked: Option<u8>,
    /// `250u8.wrapping_add(10)`：模 256 回绕，得到 4。
    pub wrapping: u8,
    /// `250u8.saturating_add(10)`：卡在 `u8::MAX`。
    pub saturating: u8,
    /// `250u8.overflowing_add(10)`：返回 (回绕结果, 是否溢出)。
    pub overflowing: (u8, bool),
}

/// 对照四种溢出处理。
pub fn overflow_examples() -> OverflowExamples {
    let a = 250u8;
    let b = 10u8;
    OverflowExamples {
        checked: a.checked_add(b),
        wrapping: a.wrapping_add(b),
        saturating: a.saturating_add(b),
        overflowing: a.overflowing_add(b),
    }
}

/// 演示遮蔽、`char` 与数组。
pub fn demo() {
    // 遮蔽：同名变量可以换类型；旧的 x 被“遮住”，不是被修改。
    let x = 5;
    let x = x + 1;
    let x = format!("现在 x 是字符串：{x}");
    println!("[ch03] shadowing -> {x}");

    let (f, k) = temperature_conversion(25.0);
    println!("[ch03] 25°C = {f:.1}°F = {k:.2}K");
    println!("[ch03] fib(10) = {}", fibonacci(10));
    println!("[ch03] collatz_steps(27) = {:?}", collatz_steps(27));
    println!("[ch03] classify(-3) = {}", classify_number(-3));
    println!("[ch03] sum_even_upto(10) = {}", sum_even_upto(10));
    println!("[ch03] countdown(4) = {:?}", countdown(4));
    println!("[ch03] overflow -> {:?}", overflow_examples());

    let ch = '中';
    println!(
        "[ch03] '{}' 占 {} 字节 UTF-8（char 本身是 4 字节）",
        ch,
        ch.len_utf8()
    );
    let arr = [1, 2, 3, 4, 5];
    println!(
        "[ch03] 数组长度是类型的一部分：{} 个元素，和 = {}",
        arr.len(),
        arr.iter().sum::<i32>()
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn temperatures_are_converted() {
        let (f, k) = temperature_conversion(0.0);
        assert!((f - 32.0).abs() < 1e-9);
        assert!((k - 273.15).abs() < 1e-9);
    }

    #[test]
    fn fibonacci_matches_known_values() {
        let values: Vec<u64> = (0..11).map(fibonacci).collect();
        assert_eq!(values, vec![0, 1, 1, 2, 3, 5, 8, 13, 21, 34, 55]);
    }

    #[test]
    fn collatz_for_27_takes_111_steps() {
        assert_eq!(collatz_steps(0), None);
        assert_eq!(collatz_steps(1), Some(0));
        assert_eq!(collatz_steps(27), Some(111));
    }

    #[test]
    fn overflow_behaviour_is_explicit() {
        let examples = overflow_examples();
        assert_eq!(examples.checked, None);
        assert_eq!(examples.wrapping, 4);
        assert_eq!(examples.saturating, u8::MAX);
        assert_eq!(examples.overflowing, (4, true));
    }

    #[test]
    fn loop_break_value_and_for_loops() {
        assert_eq!(countdown(0), Vec::<u32>::new());
        assert_eq!(countdown(4), vec![4, 3, 2, 1]);
        assert_eq!(sum_even_upto(10), 30);
    }

    #[test]
    fn classify_uses_if_expression() {
        assert_eq!(classify_number(-2), "negative");
        assert_eq!(classify_number(0), "zero");
        assert_eq!(classify_number(4), "positive even");
        assert_eq!(classify_number(5), "positive odd");
    }

    #[test]
    fn const_is_usable_in_const_context() {
        const LIMIT: u32 = MAX_POINTS / 100; // 1000，编译期计算
        assert_eq!(LIMIT, 1000);
    }
}
