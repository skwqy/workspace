//! # TRPL 第 6 章 · 枚举与模式匹配
//!
//! **对应阅读**：[枚举和模式匹配](https://kaisery.github.io/trpl-zh-cn/ch06-00-enums.html)
//!
//! ## 先带走这三件事
//!
//! 1. 枚举的每个变体可以带**不同类型和数量的数据**；`match` 必须穷尽所有可能，或显式用 `_` 兜底。
//! 2. `Option<T>` 把“可能没有值”放进类型系统，替代 `null`；`match` / `if let` / `let else` 是三种常用拆法。
//! 3. `if let` 只关心一个分支；`let Some(x) = ... else { ... }` 用于“不匹配就提前返回/发散”，常配 `?` 风格的校验。
//!
//! ## 代码地图
//!
//! - [`IpAddr`]：变体带数据的枚举 + `match` 穷尽。
//! - [`Message`]：四种不同形态的变体（单元 / 结构体式 / 元组式），演示方法里的 `match`。
//! - [`plus_one`]：`Option<T>` 的标准处理。
//! - [`parse_positive`]：`let ... else` 提前返回。
//! - [`describe_number`]：`match` 守卫、或模式、范围模式、`@` 绑定。
//!
//! ## 常见坑
//!
//! - `if let` 只处理匹配分支，**不会**让编译器检查你是否漏了别的变体；关键业务逻辑优先写完整 `match`。
//! - `match` 的每个分支必须返回相同类型；不同分支的表达式类型要一致。
//! - `Option<&T>` 和 `&Option<T>` 不一样：优先用 `.as_ref()` 得到 `Option<&T>`，别急着 `clone()`。
//!
//! ## 运行
//!
//! `cargo run --bin tour -- 06`；测试：`cargo test trpl::ch06_enums`

/// IP 地址：两个变体携带不同数据。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IpAddr {
    /// IPv4 四段。
    V4(u8, u8, u8, u8),
    /// IPv6 文本形式。
    V6(String),
}

impl IpAddr {
    /// 把地址转成可读字符串。
    pub fn to_text(&self) -> String {
        match self {
            // 这里 `self` 是 `&IpAddr`，所以绑定到的是 `&u8` / `&String`。
            IpAddr::V4(a, b, c, d) => format!("{a}.{b}.{c}.{d}"),
            IpAddr::V6(s) => s.clone(),
        }
    }

    /// 是否回环地址（`127.0.0.1` 或 `::1`）。
    pub fn is_loopback(&self) -> bool {
        match self {
            IpAddr::V4(127, 0, 0, 1) => true,
            IpAddr::V4(..) => false,
            IpAddr::V6(s) => s == "::1",
        }
    }
}

/// 不同形态的枚举变体。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    /// 单元变体。
    Quit,
    /// 结构体式变体。
    Move { x: i32, y: i32 },
    /// 元组变体。
    Write(String),
    /// 多个同类型字段的元组变体。
    ChangeColor(u8, u8, u8),
}

impl Message {
    /// 用 `match` 读取每个变体的数据。
    pub fn call(&self) -> String {
        match self {
            Message::Quit => String::from("quit"),
            Message::Move { x, y } => format!("move to ({x}, {y})"),
            Message::Write(text) => format!("write {text:?}"),
            Message::ChangeColor(r, g, b) => format!("rgb({r}, {g}, {b})"),
        }
    }
}

/// `Option` 的经典用法：有值就 +1，没有仍然是 `None`。
// 用 match 写法对照 `input.map(|n| n + 1)`；两者等价，map 更简洁。
#[allow(clippy::manual_map)]
pub fn plus_one(input: Option<i32>) -> Option<i32> {
    match input {
        Some(n) => Some(n + 1),
        None => None,
    }
}

/// `let ... else`：不满足模式时走 `else` 分支，`else` 必须发散（`return` / `break` / `panic!`）。
pub fn parse_positive(raw: &str) -> Result<u32, String> {
    let Ok(value) = raw.trim().parse::<u32>() else {
        return Err(format!("无法把 {:?} 解析为非负整数", raw.trim()));
    };
    let 1..=1000 = value else {
        return Err(format!("{value} 不在 1..=1000 内"));
    };
    Ok(value)
}

/// `match` 守卫、或模式、范围模式与 `@` 绑定。
// 这里故意写 `1 | 2 | 3` 展示或模式，与下一行的范围模式 `4..=9` 对照。
#[allow(clippy::manual_range_patterns)]
pub fn describe_number(n: i32) -> String {
    match n {
        0 => String::from("zero"),
        x if x < 0 => format!("negative {x}"),
        1 | 2 | 3 => format!("small positive {n}"),
        4..=9 => format!("medium digit {n}"),
        value @ 10..=99 => format!("two-digit {value}"),
        other => format!("large {other}"),
    }
}

/// `if let` 只关心一种情况：找出 Vec 中第一个偶数。
pub fn first_even(values: &[i32]) -> Option<i32> {
    if let Some(value) = values.iter().copied().find(|value| value % 2 == 0) {
        return Some(value);
    }
    None
}

/// 演示。
pub fn demo() {
    let home = IpAddr::V4(127, 0, 0, 1);
    let loopback = IpAddr::V6(String::from("::1"));
    let office = IpAddr::V4(192, 168, 1, 10);
    println!(
        "[ch06] {home:?} -> {} loopback={}",
        home.to_text(),
        home.is_loopback()
    );
    println!(
        "[ch06] {office:?} -> {} loopback={}",
        office.to_text(),
        office.is_loopback()
    );
    println!(
        "[ch06] {} loopback={}",
        loopback.to_text(),
        loopback.is_loopback()
    );

    let messages = [
        Message::Quit,
        Message::Move { x: 10, y: 20 },
        Message::Write(String::from("hello")),
        Message::ChangeColor(255, 0, 0),
    ];
    for message in &messages {
        println!("[ch06] {:?} => {}", message, message.call());
    }

    println!("[ch06] plus_one(Some(5)) = {:?}", plus_one(Some(5)));
    println!("[ch06] plus_one(None) = {:?}", plus_one(None));
    println!("[ch06] parse_positive(\"42\") = {:?}", parse_positive("42"));
    println!("[ch06] parse_positive(\"0\") = {:?}", parse_positive("0"));
    for n in [0, -5, 2, 7, 42, 1000] {
        println!("[ch06] describe_number({n}) = {}", describe_number(n));
    }
    println!(
        "[ch06] first_even([1,3,4,6]) = {:?}",
        first_even(&[1, 3, 4, 6])
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ip_variants_format_and_detect_loopback() {
        assert_eq!(IpAddr::V4(127, 0, 0, 1).to_text(), "127.0.0.1");
        assert!(IpAddr::V4(127, 0, 0, 1).is_loopback());
        assert!(!IpAddr::V4(10, 0, 0, 1).is_loopback());
        assert!(IpAddr::V6(String::from("::1")).is_loopback());
        assert!(!IpAddr::V6(String::from("2001:db8::1")).is_loopback());
    }

    #[test]
    fn message_variants_are_exhaustively_matched() {
        assert_eq!(Message::Quit.call(), "quit");
        assert_eq!(Message::Move { x: -1, y: 3 }.call(), "move to (-1, 3)");
        assert_eq!(Message::Write("hi".into()).call(), "write \"hi\"");
        assert_eq!(Message::ChangeColor(1, 2, 3).call(), "rgb(1, 2, 3)");
    }

    #[test]
    fn option_helpers() {
        assert_eq!(plus_one(Some(41)), Some(42));
        assert_eq!(plus_one(None), None);
        assert_eq!(first_even(&[1, 3, 5]), None);
        assert_eq!(first_even(&[1, 3, 4, 6]), Some(4));
    }

    #[test]
    fn let_else_rejects_bad_inputs() {
        assert_eq!(parse_positive(" 42 "), Ok(42));
        assert!(parse_positive("abc").is_err());
        assert!(parse_positive("0").is_err());
        assert!(parse_positive("1001").is_err());
    }

    #[test]
    fn match_guards_ranges_and_bindings() {
        assert_eq!(describe_number(0), "zero");
        assert_eq!(describe_number(-9), "negative -9");
        assert_eq!(describe_number(2), "small positive 2");
        assert_eq!(describe_number(7), "medium digit 7");
        assert_eq!(describe_number(42), "two-digit 42");
        assert_eq!(describe_number(1000), "large 1000");
    }
}
