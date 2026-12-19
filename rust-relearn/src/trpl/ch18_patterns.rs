//! # TRPL 第 18 章 · 模式与匹配
//!
//! **对应阅读**：[模式与匹配](https://kaisery.github.io/trpl-zh-cn/ch18-00-patterns.html)
//!
//! ## 先带走这三件事
//!
//! 1. 模式出现在：`match` 分支、`if let`、`while let`、`for`、`let`、函数参数、闭包参数。
//! 2. **可反驳 vs 不可反驳**：`let` / 函数参数必须用不可反驳模式；`match` 分支 / `if let` 可以用可反驳模式。
//! 3. `match` 按顺序检查、**首个匹配分支胜出**；`|` 或模式、`..` 忽略剩余、`@` 绑定同时测试、
//!    守卫 `if` 失败会继续尝试后面的分支。
//!
//! ## 代码地图
//!
//! - [`Point`] / [`Message`]：结构体、枚举、嵌套结构解构。
//! - [`describe_slice`]：切片模式 `[]` / `[one]` / `[first, rest @ ..]` / `[first, .., last]`。
//! - [`classify_pair`]：元组 + 守卫 + 或模式。
//! - [`let_else_parse`]：不可反驳的 `let ... else`（`else` 必须发散）。
//! - [`drain_values`]：用 `while let` 逐个消费迭代器（教学写法；实际代码更推荐 `for`）。
//!
//! ## 常见坑
//!
//! - 匹配 `&T` 时 Rust 会按**默认绑定模式**自动解引用：现在写 `Some(x)` 时 `x: &i32`。
//!   **2024 Edition 收紧了 match ergonomics**：在默认绑定模式为 `ref`/`ref mut` 时，不能再写
//!   `mut` / `ref` / `ref mut` 来“覆盖”它（例如 `Some(&mut x)` 在某些场景需要改写）。
//! - 匹配范围必须穷尽；用 `_` 会关闭“新增变体时编译器提醒你”的好处，公共逻辑尽量穷尽匹配。
//! - 守卫里的 `if` 不参与穷尽性检查：`Some(x) if x > 0 => ...` 仍需要覆盖 `Some(_)`。
//!
//! ## 运行
//!
//! `cargo run --bin tour -- 18`；测试：`cargo test trpl::ch18_patterns`

/// 二维点：用于结构体解构。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Point {
    /// x 坐标。
    pub x: i32,
    /// y 坐标。
    pub y: i32,
}

/// 消息枚举：用于嵌套解构。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Message {
    /// 退出。
    Quit,
    /// 移动。
    Move { x: i32, y: i32 },
    /// 写入。
    Write(String),
    /// 改颜色。
    ChangeColor(i32, i32, i32),
}

/// 把结构体字段直接解构到局部变量。
pub fn point_distance_manhattan(point: Point) -> i32 {
    let Point { x, y } = point;
    x.abs() + y.abs()
}

/// 重命名解构、忽略字段与嵌套解构。
pub fn describe_message(message: &Message) -> String {
    match message {
        Message::Quit => String::from("quit"),
        Message::Move { x: 0, y } => format!("vertical move to y={y}"),
        Message::Move { x, y } => format!("move to ({x}, {y})"),
        Message::Write(text) if text.is_empty() => String::from("write <empty>"),
        Message::Write(text) => format!("write {text:?}"),
        Message::ChangeColor(red, _, blue) => format!("color with r={red}, b={blue}"), // `_` 忽略绿色
    }
}

/// 切片模式：空、单元素、至少两个元素（取首尾）、或前缀绑定。
pub fn describe_slice(slice: &[i32]) -> String {
    match slice {
        [] => String::from("empty"),
        [only] => format!("one element: {only}"),
        [first, .., last] => format!("first={first}, last={last}, len={}", slice.len()),
    }
}

/// 取前缀和剩余部分：`rest @ ..` 在匹配 `&[i32]` 时绑定到 `&[i32]`。
pub fn split_head(slice: &[i32]) -> Option<(i32, &[i32])> {
    match slice {
        [] => None,
        [head, rest @ ..] => Some((*head, rest)),
    }
}

/// 元组模式 + 守卫 + 或模式。
pub fn classify_pair(pair: (i32, i32)) -> String {
    match pair {
        (0, 0) => String::from("origin"),
        (x, y) if x == y => format!("diagonal at {x}"),
        (x, 0) | (0, x) => format!("on axis at {x}"),
        (x, y) if x > 0 && y > 0 => format!("first quadrant ({x}, {y})"),
        (x, y) => format!("other ({x}, {y})"),
    }
}

/// `@` 绑定：既测试范围，又把值绑定到变量。
pub fn describe_age(age: u32) -> String {
    match age {
        0..=12 => format!("child age {age}"),
        age @ 13..=19 => format!("teenager age {age}"),
        age @ 20..=64 => format!("adult age {age}"),
        age => format!("senior age {age}"),
    }
}

/// `let ... else`：模式不匹配时提前返回；`else` 块必须发散。
pub fn let_else_parse(input: &str) -> Result<(i32, i32), String> {
    let Some((left, right)) = input.split_once(',') else {
        return Err(format!("缺少逗号：{input:?}"));
    };
    let Ok(x) = left.trim().parse::<i32>() else {
        return Err(format!("左边不是整数：{left:?}"));
    };
    let Ok(y) = right.trim().parse::<i32>() else {
        return Err(format!("右边不是整数：{right:?}"));
    };
    Ok((x, y))
}

/// 用 `while let` 逐个消费迭代器的 `next()`。
// 这里刻意演示 `while let` 写法；实际代码更推荐 `for` 循环（clippy 的 while_let_on_iterator）。
#[allow(clippy::while_let_on_iterator)]
pub fn drain_values(mut iter: impl Iterator<Item = i32>) -> Vec<i32> {
    let mut out = Vec::new();
    while let Some(value) = iter.next() {
        out.push(value * 2);
    }
    out
}

/// 演示。
pub fn demo() {
    println!(
        "[ch18] manhattan = {}",
        point_distance_manhattan(Point { x: -3, y: 4 })
    );
    let messages = [
        Message::Quit,
        Message::Move { x: 0, y: 5 },
        Message::Move { x: 2, y: 7 },
        Message::Write(String::new()),
        Message::Write(String::from("hi")),
        Message::ChangeColor(255, 0, 128),
    ];
    for message in &messages {
        println!("[ch18] {:?} => {}", message, describe_message(message));
    }
    println!(
        "[ch18] describe_slice([1,2,3]) = {}",
        describe_slice(&[1, 2, 3])
    );
    println!("[ch18] describe_slice([1]) = {}", describe_slice(&[1]));
    println!("[ch18] describe_slice([]) = {}", describe_slice(&[]));
    println!("[ch18] split_head([1,2,3]) = {:?}", split_head(&[1, 2, 3]));
    println!(
        "[ch18] classify_pair((-2,-2)) = {}",
        classify_pair((-2, -2))
    );
    println!("[ch18] describe_age(15) = {}", describe_age(15));
    println!(
        "[ch18] let_else_parse(\"3, 4\") = {:?}",
        let_else_parse("3, 4")
    );
    println!("[ch18] let_else_parse(\"3;\") = {:?}", let_else_parse("3;"));
    println!("[ch18] drain_values(1..=4) = {:?}", drain_values(1..=4));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn destructure_struct_and_nested_enum() {
        assert_eq!(point_distance_manhattan(Point { x: -3, y: 4 }), 7);
        assert_eq!(describe_message(&Message::Quit), "quit");
        assert_eq!(
            describe_message(&Message::Move { x: 0, y: 5 }),
            "vertical move to y=5"
        );
        assert_eq!(
            describe_message(&Message::Move { x: 2, y: 7 }),
            "move to (2, 7)"
        );
        assert_eq!(
            describe_message(&Message::Write(String::new())),
            "write <empty>"
        );
        assert_eq!(
            describe_message(&Message::Write(String::from("hi"))),
            "write \"hi\""
        );
        assert_eq!(
            describe_message(&Message::ChangeColor(255, 0, 128)),
            "color with r=255, b=128"
        );
    }

    #[test]
    fn slice_patterns_and_binding() {
        assert_eq!(describe_slice(&[]), "empty");
        assert_eq!(describe_slice(&[7]), "one element: 7");
        assert_eq!(describe_slice(&[1, 2, 3]), "first=1, last=3, len=3");
        assert_eq!(describe_slice(&[1, 2]), "first=1, last=2, len=2");
        assert_eq!(split_head(&[]), None);
        assert_eq!(split_head(&[1, 2, 3]), Some((1, &[2, 3][..])));
        assert_eq!(split_head(&[1]), Some((1, &[][..])));
    }

    #[test]
    fn guards_or_patterns_and_at_bindings() {
        assert_eq!(classify_pair((0, 0)), "origin");
        assert_eq!(classify_pair((3, 3)), "diagonal at 3");
        assert_eq!(classify_pair((-4, 0)), "on axis at -4");
        assert_eq!(classify_pair((0, 6)), "on axis at 6");
        assert_eq!(classify_pair((2, 5)), "first quadrant (2, 5)");
        assert_eq!(classify_pair((-2, 5)), "other (-2, 5)");

        assert_eq!(describe_age(7), "child age 7");
        assert_eq!(describe_age(15), "teenager age 15");
        assert_eq!(describe_age(30), "adult age 30");
        assert_eq!(describe_age(70), "senior age 70");
    }

    #[test]
    fn let_else_requires_irrefutable_pattern_and_works() {
        assert_eq!(let_else_parse(" -3, 4 "), Ok((-3, 4)));
        assert!(let_else_parse("3;4").is_err());
        assert!(let_else_parse("x,4").is_err());
        assert!(let_else_parse("3,y").is_err());
    }

    #[test]
    fn while_let_consumes_iterator() {
        assert_eq!(drain_values(1..=4), vec![2, 4, 6, 8]);
        assert!(drain_values(std::iter::empty()).is_empty());
    }
}
