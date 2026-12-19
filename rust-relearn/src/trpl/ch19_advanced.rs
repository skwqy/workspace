//! # TRPL 第 19 章 · 高级特性
//!
//! **对应阅读**：[高级特性](https://kaisery.github.io/trpl-zh-cn/ch19-00-advanced-features.html)
//!
//! ## 先带走这三件事
//!
//! 1. **`unsafe` 不是关闭借用检查**：它只允许五类操作（解引用裸指针、调用 unsafe 函数 / extern、
//!    访问可变静态量、实现 unsafe trait、读写 union 字段）。每一次使用都要写 `SAFETY` 理由。
//!    **2024 Edition 强制 `unsafe extern "C" { ... }`，且 `#[no_mangle]` 等属性要写成 `#[unsafe(no_mangle)]`**。
//! 2. 高级 trait 语法：关联类型、默认泛型参数、完全限定语法 `<Type as Trait>::item`、
//!    超 trait（supertrait）、newtype 绕过孤儿规则。类型别名只是别名，newtype 是**新类型**。
//! 3. `macro_rules!` 是声明式宏：按 token 规则展开；`$x:expr` 等片段说明符决定能匹配什么。
//!    **2024 的 `expr` 片段也会匹配 `const { ... }` 和 `_`**，旧行为可用 `expr_2021`。
//!
//! ## 代码地图
//!
//! - [`raw_pointer_demo`] / [`get_unchecked_ref`]：裸指针与 unsafe 函数契约。
//! - [`apply_twice`]：函数指针 `fn(i32) -> i32`；[`macro_demo`]：局部 `macro_rules!`。
//! - [`Animal`] / [`Dog`]：完全限定语法消除同名的固有方法与 trait 方法歧义。
//! - [`array_sum`]：const 泛型；[`generic_unsized`]：`?Sized`。
//! - [`Kilometers`] / [`Pair`]：类型别名。
//!
//! ## `static mut` 引用在 2024 是错误
//!
//! ```compile_fail
//! static mut COUNTER: u32 = 0;
//! fn main() {
//!     // 2024 起默认拒绝：creating a shared reference to mutable static is disallowed (E0793)
//!     let r = unsafe { &COUNTER };
//!     println!("{r}");
//! }
//! ```
//!
//! 需要全局可变状态时，用 `Atomic*`、`Mutex`、`OnceLock` 等同步原语，或把裸指针按约定转成地址操作；
//! **不要**用 `static mut` 作为“方便的全局变量”。
//!
//! ## `extern` 块在 2024 必须标注 `unsafe`
//!
//! ```compile_fail
//! // 2024 中缺少 `unsafe` 关键字会报错：
//! // extern blocks must be unsafe
//! extern "C" {
//!     fn strlen(s: *const std::ffi::c_char) -> usize;
//! }
//! ```
//!
//! 正确写法：`unsafe extern "C" { fn strlen(...); }`，调用时还需要单个 `unsafe { ... }` 块。
//!
//! ## 运行
//!
//! `cargo run --bin tour -- 19`；测试：`cargo test trpl::ch19_advanced`

/// 裸指针演示：修改通过 `*mut i32` 完成，并在 `SAFETY` 里说明指针来源与有效性。
pub fn raw_pointer_demo() -> (usize, i32) {
    let mut value = 10;
    let ptr: *mut i32 = &raw mut value;
    let address = ptr as usize;
    // SAFETY: `ptr` 来自仍然存活的栈变量 `value`，类型/对齐正确；写入期间没有其他引用被使用。
    unsafe {
        *ptr += 5;
    }
    (address, value)
}

/// 不安全函数示例：越界检查交给调用者，函数体里仍然单独写 `unsafe` 块。
///
/// # Safety
///
/// 调用者必须保证 `index < slice.len()`。否则返回的引用会指向越界内存，属于未定义行为。
///
/// # Examples
///
/// ```
/// use rust_relearn::trpl::ch19_advanced::get_unchecked_ref;
/// let values = [10, 20, 30];
/// // SAFETY: index 1 < 3
/// let second = unsafe { get_unchecked_ref(&values, 1) };
/// assert_eq!(*second, 20);
/// ```
pub unsafe fn get_unchecked_ref<T>(slice: &[T], index: usize) -> &T {
    // SAFETY: 前置条件由调用者按 # Safety 保证（index < slice.len()）。
    unsafe { slice.get_unchecked(index) }
}

/// 函数指针示例：接收 `fn(i32) -> i32`（无捕获的函数或闭包都能转成它）。
pub fn apply_twice(function: fn(i32) -> i32, value: i32) -> i32 {
    function(function(value))
}

/// `macro_rules!` 局部演示：`my_vec!` 与 `max_of!`。
pub fn macro_demo() -> (Vec<i32>, i32) {
    macro_rules! my_vec {
        () => { Vec::new() };
        ($($element:expr),+ $(,)?) => { vec![$($element),+] };
    }
    macro_rules! max_of {
        ($left:expr, $right:expr) => {
            if $left > $right { $left } else { $right }
        };
    }
    let values: Vec<i32> = my_vec![3, 1, 4, 1, 5,];
    let maximum = max_of!(3 + 4, 2 * 3);
    (values, maximum)
}

/// 超 trait 与完全限定语法示例：固有方法 `Dog::baby_name` 与 trait 方法同名。
pub trait Animal {
    /// 物种的叫声。
    fn baby_name() -> &'static str;
}

/// 狗。
pub struct Dog;

impl Animal for Dog {
    fn baby_name() -> &'static str {
        "puppy"
    }
}

impl Dog {
    /// 固有方法，恰好与 `Animal::baby_name` 同名。
    pub fn baby_name() -> &'static str {
        "Spot"
    }
}

/// 演示 `Dog::baby_name()` 与 `<Dog as Animal>::baby_name()` 的区别。
pub fn qualified_syntax_demo() -> (&'static str, &'static str) {
    (Dog::baby_name(), <Dog as Animal>::baby_name())
}

/// const 泛型：数组长度 `N` 是类型的一部分，可以参与编译期计算。
pub fn array_sum<const N: usize>(values: [i32; N]) -> i32 {
    let mut sum = 0;
    for value in values {
        sum += value;
    }
    sum
}

/// `?Sized`：放宽默认的 `Sized` 约束，接受 `str` 这样的动态大小类型（通过引用传入）。
pub fn generic_unsized<T: ?Sized + AsRef<str>>(value: &T) -> usize {
    value.as_ref().len()
}

/// 类型别名：`Kilometers` 与 `i32` 是完全相同的类型（不是新类型）。
pub type Kilometers = i32;

/// 类型别名也可以给复杂类型起名。
pub type Pair = (i32, i32);

/// 类型别名不会带来类型安全：公里和英里都是 `i32` 时可以混用。
pub fn add_distances(a: Kilometers, b: Kilometers) -> Kilometers {
    a + b
}

/// 演示。
pub fn demo() {
    let (address, value) = raw_pointer_demo();
    println!("[ch19] raw pointer address = {address:#x}，value = {value}");

    let numbers = [10, 20, 30];
    // SAFETY: 下标 1 一定小于 len=3。
    let second = unsafe { get_unchecked_ref(&numbers, 1) };
    println!("[ch19] get_unchecked_ref(&numbers, 1) = {second}");

    let double = |value: i32| value * 2;
    let product = apply_twice(double, 3);
    println!("[ch19] apply_twice(double, 3) = {product}");

    let (values, maximum) = macro_demo();
    println!("[ch19] macro_demo = {values:?}, max_of!(7, 6) = {maximum}");
    println!("[ch19] qualified syntax = {:?}", qualified_syntax_demo());
    println!("[ch19] array_sum([1,2,3]) = {}", array_sum([1, 2, 3]));
    println!(
        "[ch19] generic_unsized(\"你好\") = {}",
        generic_unsized("你好")
    );
    println!("[ch19] add_distances = {}", add_distances(3, 4));
    let pair: Pair = (1, 2);
    println!("[ch19] Pair alias = {pair:?}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_pointer_points_to_live_local() {
        let (address, value) = raw_pointer_demo();
        assert_eq!(value, 15);
        assert_ne!(address, 0);
    }

    #[test]
    fn unchecked_access_documented_and_tested() {
        let values = [String::from("a"), String::from("b")];
        // SAFETY: 0 < values.len()
        let first = unsafe { get_unchecked_ref(&values, 0) };
        assert_eq!(first, "a");
    }

    #[test]
    fn function_pointers_and_non_capturing_closures() {
        fn triple(value: i32) -> i32 {
            value * 3
        }
        assert_eq!(apply_twice(triple, 2), 18);
        let add_one = |value| value + 1;
        let fp: fn(i32) -> i32 = add_one;
        assert_eq!(apply_twice(fp, 1), 3);
    }

    #[test]
    fn macros_expand_to_expected_values() {
        let (values, maximum) = macro_demo();
        assert_eq!(values, vec![3, 1, 4, 1, 5]);
        assert_eq!(maximum, 7);
    }

    #[test]
    fn qualified_syntax_disambiguates_same_name() {
        assert_eq!(qualified_syntax_demo(), ("Spot", "puppy"));
    }

    #[test]
    fn const_generics_and_unsized_generics() {
        assert_eq!(array_sum([]), 0);
        assert_eq!(array_sum([1, 2, 3]), 6);
        assert_eq!(generic_unsized("Rust"), 4);
        assert_eq!(generic_unsized(&String::from("你好")), 6);
        // T = str（?Sized）：通过 &str 传入。
        let text: &str = "abc";
        assert_eq!(generic_unsized(text), 3);
    }

    #[test]
    fn type_aliases_are_the_same_type() {
        let distance: Kilometers = 5;
        let number: i32 = distance; // 同一个类型，无需转换
        assert_eq!(number, 5);
        assert_eq!(add_distances(2, 3), 5);
        let _: Pair = (2, 3);
    }
}
