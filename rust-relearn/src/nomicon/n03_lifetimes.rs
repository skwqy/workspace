//! # Nomicon 03 · Ownership、Lifetimes、HRTB、Subtyping & Variance
//!
//! **对应阅读**：
//! [所有权](https://nomicon.purewhite.io/ownership.html)、
//! [生命周期](https://nomicon.purewhite.io/lifetimes.html)、
//! [HRTB](https://nomicon.purewhite.io/hrtb.html)、
//! [型变](https://nomicon.purewhite.io/subtyping.html)、
//! [PhantomData](https://nomicon.purewhite.io/phantom-data.html)
//!
//! ## 先带走这三件事
//!
//! 1. **生命周期是约束，不是运行时对象**。`&'a T` 表示“借用至少持续到 `'a`”；生命周期参数不能延长数据寿命。
//! 2. **型变描述“生命周期/泛型参数的子类型关系能否传递”**：
//!    - `&'a T` / `Box<T>` / `Vec<T>` / `PhantomData<T>`：**协变**（`'static` 可当更短的 `'a` 用）；
//!    - `fn(T) -> U`：对参数 `T` **逆变**、对返回值 `U` **协变**；
//!    - `&'a mut T` 对 `'a` 协变、对 `T` **不变**；`UnsafeCell<T>` / `Cell<T>` / `RefCell<T>` **不变**。
//! 3. **`PhantomData<T>` 不占空间**，但告诉编译器“这个类型逻辑上拥有/使用/借用了 T”，
//!    从而影响 drop check、auto traits（`Send`/`Sync`）与型变。
//!
//! ## 代码地图
//!
//! - [`SliceIter`]：带生命周期的结构体与 `Iterator` 实现。
//! - [`hrtb_demo`]：`for<'a> Fn(&'a str) -> &'a str` 的用法（闭包与函数都要对所有生命周期成立）。
//! - [`static_str_as`]：协变的直接体现——`&'static str` 可以当任意更短的 `&'a str`。
//! - [`Tagged`]：`PhantomData<T>` 标记“逻辑上拥有 T”，但不增加大小。
//! - [`Covariant`] / [`Invariant`] / [`Contravariant`]：用 `PhantomData` 构造不同型变的标记类型。
//! - [`variance_table`]：常见类型的型变速查。
//!
//! ## 下面这个函数无法编译：返回局部变量的引用（E0515）
//!
//! ```compile_fail,E0515
//! fn dangling<'a>() -> &'a str {
//!     let local = String::from("temporary");
//!     &local // 错误：local 在函数结束时被丢弃
//! }
//! ```
//!
//! ## 运行
//!
//! `cargo run --bin tour -- nomicon 03`；测试：`cargo test nomicon::n03_lifetimes`

use std::marker::PhantomData;

/// 带生命周期的切片迭代器：结构体持有 `&'a [T]`。
#[derive(Debug, Clone)]
pub struct SliceIter<'a, T> {
    slice: &'a [T],
    index: usize,
}

impl<'a, T> SliceIter<'a, T> {
    /// 从切片创建迭代器。
    pub const fn new(slice: &'a [T]) -> Self {
        Self { slice, index: 0 }
    }

    /// 剩余元素数量。
    pub const fn remaining(&self) -> usize {
        self.slice.len() - self.index
    }
}

impl<'a, T> Iterator for SliceIter<'a, T> {
    type Item = &'a T;

    fn next(&mut self) -> Option<Self::Item> {
        let item = self.slice.get(self.index)?;
        self.index += 1;
        Some(item)
    }

    fn size_hint(&self) -> (usize, Option<usize>) {
        let remaining = self.remaining();
        (remaining, Some(remaining))
    }
}

impl<T> ExactSizeIterator for SliceIter<'_, T> {}

/// 使用带生命周期的自定义迭代器。
pub fn iterate_twice<'a>(slice: &'a [i32]) -> SliceIter<'a, i32> {
    SliceIter::new(slice)
}

/// 接收任意对输入/输出生命周期一致的函数（HRTB：`for<'a> Fn(&'a str) -> &'a str`）。
pub fn apply_str_fn<F>(function: F, input: &str) -> usize
where
    F: for<'a> Fn(&'a str) -> &'a str,
{
    function(input).len()
}

/// HRTB 演示：函数项与闭包都能满足 `for<'a> Fn(&'a str) -> &'a str`。
pub fn hrtb_demo() -> (usize, usize) {
    fn first_word(text: &str) -> &str {
        text.split_whitespace().next().unwrap_or("")
    }
    let first_len = apply_str_fn(first_word, "hello world");
    let prefix_len = apply_str_fn(|text| &text[..text.len().min(2)], "rust");
    (first_len, prefix_len)
}

/// 协变示例：`&'static str` 可以当作任意更短的 `&'a str` 使用。
pub fn static_str_as<'a>(value: &'static str) -> &'a str {
    value
}

/// 用 `PhantomData<T>` 标记“逻辑上拥有一个 T”，但自身不持有字段。
///
/// `PhantomData<T>` 是零大小类型：`size_of::<Tagged<u64>>() == size_of::<u32>()`，
/// 但它让 `Tagged<T>` 对 `T` 协变，并让 drop check 认为它可能 drop `T`。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Tagged<T> {
    /// 实际的负载。
    pub value: u32,
    marker: PhantomData<T>,
}

impl<T> Tagged<T> {
    /// 创建一个标记值。
    pub const fn new(value: u32) -> Self {
        Self {
            value,
            marker: PhantomData,
        }
    }
}

/// 协变标记：与 `T` 同向（`PhantomData<T>`）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Covariant<T>(PhantomData<T>);

/// 不变标记：`fn(T) -> T` 对参数逆变、对返回值协变，合起来不变。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Invariant<T>(PhantomData<fn(T) -> T>);

/// 逆变标记：`fn(T)` 只在参数位置使用 `T`。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Contravariant<T>(PhantomData<fn(T)>);

impl<T> Covariant<T> {
    /// 创建标记（不持有值）。
    pub const fn new() -> Self {
        Self(PhantomData)
    }
}

impl<T> Default for Covariant<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Invariant<T> {
    /// 创建标记。
    pub const fn new() -> Self {
        Self(PhantomData)
    }
}

impl<T> Default for Invariant<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Contravariant<T> {
    /// 创建标记。
    pub const fn new() -> Self {
        Self(PhantomData)
    }
}

impl<T> Default for Contravariant<T> {
    fn default() -> Self {
        Self::new()
    }
}

/// 常见类型的型变速查表：（类型形状, 型变规则）。
pub fn variance_table() -> [(&'static str, &'static str); 8] {
    [
        ("&'a T", "对 'a 协变；对 T 协变"),
        ("&'a mut T", "对 'a 协变；对 T 不变"),
        ("Box<T> / Vec<T> / Option<T>", "对 T 协变"),
        ("fn(T) -> U", "对 T 逆变；对 U 协变"),
        ("UnsafeCell<T> / Cell<T> / RefCell<T>", "对 T 不变"),
        ("*const T", "对 T 协变（但仍受借用/别名规则约束）"),
        ("*mut T", "对 T 不变（Nomicon 表：不协变）"),
        (
            "PhantomData<T> / PhantomData<fn(T)> / PhantomData<fn(T)->T>",
            "协变 / 逆变 / 不变",
        ),
    ]
}

/// 演示。
pub fn demo() {
    let values = [10, 20, 30];
    let iter = iterate_twice(&values);
    println!(
        "[n03] SliceIter remaining = {} -> {:?}",
        iter.remaining(),
        iter.collect::<Vec<_>>()
    );
    println!("[n03] hrtb_demo = {:?}", hrtb_demo());

    let local = String::from("short-lived");
    let shortened: &str = static_str_as("static string");
    println!(
        "[n03] static_str_as 长度 = {}（局部变量长度 = {}）",
        shortened.len(),
        local.len()
    );

    let tagged = Tagged::<String>::new(7);
    println!(
        "[n03] Tagged<u32> size={}，Tagged<String> size={}（PhantomData 不占空间）",
        std::mem::size_of::<Tagged<u32>>(),
        std::mem::size_of::<Tagged<String>>()
    );
    println!("[n03] tagged.value = {}", tagged.value);
    let _ = (
        Covariant::<u8>::new(),
        Invariant::<u8>::new(),
        Contravariant::<u8>::new(),
    );

    for (shape, rule) in variance_table() {
        println!("[n03] {shape}: {rule}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lifetime_struct_iterator() {
        let values = [1, 2, 3];
        let mut iter = iterate_twice(&values);
        assert_eq!(iter.size_hint(), (3, Some(3)));
        assert_eq!(iter.next(), Some(&1));
        assert_eq!(iter.remaining(), 2);
        assert_eq!(iter.collect::<Vec<_>>(), vec![&2, &3]);

        let empty: [i32; 0] = [];
        assert_eq!(iterate_twice(&empty).count(), 0);
    }

    #[test]
    fn hrtb_accepts_fn_and_closure() {
        assert_eq!(hrtb_demo(), (5, 2));
        assert_eq!(apply_str_fn(|s| s, "abc"), 3);
    }

    #[test]
    fn covariance_lets_static_outlive_any_shorter_lifetime() {
        let short = String::from("local");
        let result: &str = {
            let from_static: &str = static_str_as("forever");
            // `from_static` 生命周期是 'static，可以被当作与局部变量相同的短生命周期使用。
            let _also_local: &str = from_static;
            from_static
        };
        assert_eq!(result, "forever");
        assert_eq!(short, "local");
    }

    #[test]
    fn phantom_data_is_zero_sized_and_preserves_value() {
        let tagged = Tagged::<String>::new(42);
        assert_eq!(tagged.value, 42);
        assert_eq!(
            std::mem::size_of::<Tagged<String>>(),
            std::mem::size_of::<u32>()
        );
        assert_eq!(std::mem::size_of::<Covariant<Vec<String>>>(), 0);
        assert_eq!(std::mem::size_of::<Invariant<Vec<String>>>(), 0);
        assert_eq!(std::mem::size_of::<Contravariant<Vec<String>>>(), 0);
        let _ = Covariant::<u8>::default();
        let _ = Invariant::<u8>::default();
        let _ = Contravariant::<u8>::default();
    }

    #[test]
    fn variance_table_is_complete() {
        let table = variance_table();
        assert_eq!(table.len(), 8);
        assert!(table.iter().any(|(shape, _)| *shape == "&'a mut T"));
    }
}
