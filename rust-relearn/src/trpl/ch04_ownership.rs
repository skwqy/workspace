//! # TRPL 第 4 章 · 认识所有权
//!
//! **对应阅读**：[认识所有权](https://kaisery.github.io/trpl-zh-cn/ch04-00-understanding-ownership.html)
//!
//! ## 先带走这三件事
//!
//! 1. **移动是默认行为**：`let b = a;`（`a: String`）之后 `a` 失效；只有实现了 `Copy` 的类型才复制。
//! 2. **同一时刻只能是**：多个 `&T`，或一个 `&mut T`，或没有借用。**NLL** 让借用持续到“最后一次使用”。
//! 3. **切片是“指针 + 长度”的借用视图**（`&str` 就是字符串切片），不带所有权，生命周期受原数据约束。
//!
//! ## 代码地图
//!
//! - [`takes_ownership`] / [`gives_ownership`] / [`clone_and_measure`]：移动、归还、显式复制。
//! - [`Point`]：`Copy` 类型在赋值/传参时自动复制。
//! - [`first_word`]：`&str` 切片 + 生命周期省略（返回的借用来自参数 `s`）。
//! - [`nll_push_demo`]：为什么 `first` 打印完就能 `push`——NLL 结束于最后一次使用。
//! - [`no_dangling`]：不能返回局部变量的引用，但可以**移交所有权**返回 `String`。
//!
//! ## 下面这些代码故意编译失败
//!
//! 文档测试（doctest）里的 `compile_fail` 会被 `cargo test` 逐一编译并确认失败，
//! 这样你可以在 RustRover 里直接看到正确的报错类型，而不用把坏代码留在源码里。
//!
//! 借出临时值的引用：
//!
//! ```compile_fail,E0716
//! let s = String::from("hi").as_str(); // 临时 String 在本语句结束就被丢掉了
//! println!("{s}");
//! ```
//!
//! ### 1. 移动后使用原变量（E0382）
//!
//! ```compile_fail,E0382
//! let s1 = String::from("hello");
//! let s2 = s1;
//! println!("{s1}, {s2}");
//! ```
//!
//! ### 2. 同时存在两个可变借用（E0499）
//!
//! ```compile_fail,E0499
//! let mut s = String::from("hello");
//! let r1 = &mut s;
//! let r2 = &mut s;
//! println!("{r1} {r2}");
//! ```
//!
//! ### 3. 不可变借用与可变借用重叠（E0502）
//!
//! ```compile_fail,E0502
//! let mut s = String::from("hello");
//! let r1 = &s;
//! let r2 = &mut s;
//! println!("{r1} {r2}");
//! ```
//!
//! ### 4. 引用不能活得比数据源久（E0597）
//!
//! ```compile_fail,E0597
//! let r;
//! {
//!     let s = String::from("temporary");
//!     r = &s;
//! }
//! println!("{r}");
//! ```
//!
//! ## 运行
//!
//! `cargo run --bin tour -- 04`；测试：`cargo test trpl::ch04_ownership`

/// 接收所有权：函数结束时由函数负责销毁 `s`。
pub fn takes_ownership(s: String) -> usize {
    s.len()
}

/// 交还所有权：把新 `String` 的所有权移动给调用方。
pub fn gives_ownership() -> String {
    String::from("from gives_ownership")
}

/// 只借用 `&String`，不能用它修改内容；调用后原变量仍然有效。
pub fn borrow_len(s: &str) -> usize {
    s.len()
}

/// 可变借用：允许修改，但同一时刻只能有这一个可变借用。
// 本章刻意保留 `&mut String`（而不是更通用的 `&mut str`）来对照 String 的借用与 clone。
#[allow(clippy::ptr_arg)]
pub fn make_uppercase(s: &mut String) {
    s.make_ascii_uppercase();
}

/// 显式 `clone()` 得到一份独立所有权，会分配并复制堆数据。
// 刻意接收 `&String` 演示“借用 String 本身”；一般函数参数更推荐写 `&str`（deref 强制转换）。
#[allow(clippy::ptr_arg)]
pub fn clone_and_measure(s: &String) -> (String, usize) {
    let cloned = s.clone();
    let len = cloned.len();
    (cloned, len)
}

/// 一个 `Copy` 类型：所有字段都是 `Copy` 且没有 `Drop`，所以赋值时复制而不是移动。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Point {
    /// x 坐标。
    pub x: i32,
    /// y 坐标。
    pub y: i32,
}

impl Point {
    /// `self` 按值传入：因为 `Point: Copy`，调用后原变量仍可用。
    pub fn translated(self, dx: i32, dy: i32) -> Point {
        Point {
            x: self.x + dx,
            y: self.y + dy,
        }
    }
}

/// 返回第一个单词的切片（或整个字符串）。返回的 `&str` **借用自 `s`**。
///
/// 这里的生命周期可以省略：一个输入引用、输出引用时，输出默认与输入同生命周期。
/// 省掉标注后的等价写法是：`fn first_word<'a>(s: &'a str) -> &'a str`。
pub fn first_word(s: &str) -> &str {
    let bytes = s.as_bytes();
    for (i, &item) in bytes.iter().enumerate() {
        if item == b' ' {
            return &s[..i];
        }
    }
    s
}

/// NLL 演示：共享借用在最后一次使用后即结束，所以后面可以可变借用并 `push`。
pub fn nll_push_demo() -> (i32, Vec<i32>) {
    let mut v = vec![1, 2, 3];
    let first = &v[0];
    let first_value = *first; // `first` 最后一次使用在这一行
    v.push(4); // 此时 &v[0] 已经结束，不冲突
    (first_value, v)
}

/// 不能返回“局部变量 `s` 的引用”，但可以把 `s` 的所有权返回。
pub fn no_dangling() -> String {
    // let s = String::from("x");
    // s.as_str()   // 错误：返回了对 s 的借用，s 在函数结束时被丢弃
    String::from("owned value travels to the caller")
}

/// 函数按值传参会移动；如果后面还要用，就要提前 `clone` 或改成传 `&T`。
pub fn move_vs_copy_demo() -> (usize, String) {
    let owned = String::from("rust");
    let len = takes_ownership(owned); // owned 在这里被移动
    // owned.len(); // 取消注释：E0382 use of moved value

    let mut copied = Point { x: 1, y: 2 };
    let moved_point = copied.translated(3, 4); // Point 是 Copy，copied 仍可用
    copied.x = 10;

    let mut owned2 = String::from("hello");
    borrow_len(&owned2);
    make_uppercase(&mut owned2);

    (
        len + moved_point.x as usize,
        format!(
            "{owned2} / {copied:?} / {}",
            clone_and_measure(&String::from("clone")).1
        ),
    )
}

/// 演示。
pub fn demo() {
    let (len, text) = move_vs_copy_demo();
    println!("[ch04] move_vs_copy -> len={len}, {text}");
    println!(
        "[ch04] first_word(\"hello world\") = {:?}",
        first_word("hello world")
    );
    println!(
        "[ch04] first_word(\"你好 Rust 世界\") = {:?}",
        first_word("你好 Rust 世界")
    );
    println!("[ch04] nll_push_demo -> {:?}", nll_push_demo());
    println!("[ch04] no_dangling -> {}", no_dangling());
    let mut s = gives_ownership();
    let (cloned, cloned_len) = clone_and_measure(&s);
    make_uppercase(&mut s);
    println!("[ch04] clone={cloned:?} ({cloned_len} bytes), uppercase={s:?}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn move_takes_ownership_but_clone_is_independent() {
        let s = String::from("hello");
        let (cloned, len) = clone_and_measure(&s);
        assert_eq!(len, 5);
        assert_eq!(s, "hello"); // s 仍有效
        assert_eq!(cloned, "hello");
        assert_eq!(takes_ownership(cloned), 5);
        // cloned 已被移动，不能再使用；takes_ownership 返回了长度。
    }

    #[test]
    fn mutable_borrow_changes_original() {
        let mut s = String::from("hello");
        assert_eq!(borrow_len(&s), 5);
        make_uppercase(&mut s);
        assert_eq!(s, "HELLO");
    }

    #[test]
    fn copy_point_does_not_move() {
        let p = Point { x: 1, y: 2 };
        let q = p.translated(3, 4);
        assert_eq!(p, Point { x: 1, y: 2 });
        assert_eq!(q, Point { x: 4, y: 6 });
    }

    #[test]
    fn first_word_stops_at_space() {
        assert_eq!(first_word("hello world"), "hello");
        assert_eq!(first_word("hello"), "hello");
        assert_eq!(first_word(""), "");
        assert_eq!(first_word("   "), "");
    }

    #[test]
    fn first_word_handles_multibyte_chars() {
        // 按字节找空格是安全的：空格 ASCII 字节不会出现在 UTF-8 多字节序列内部。
        assert_eq!(first_word("你好 Rust 世界"), "你好");
        assert_eq!("你好".len(), 6); // 两个汉字各 3 字节
    }

    #[test]
    fn nll_allows_push_after_last_use() {
        let (first, v) = nll_push_demo();
        assert_eq!(first, 1);
        assert_eq!(v, vec![1, 2, 3, 4]);
    }

    #[test]
    fn returned_owned_string_is_valid() {
        let s = no_dangling();
        assert!(s.starts_with("owned"));
    }
}
