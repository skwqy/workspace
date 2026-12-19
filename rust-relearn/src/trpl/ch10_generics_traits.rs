//! # TRPL 第 10 章 · 泛型、Trait 与生命周期
//!
//! **对应阅读**：[泛型、trait 和生命周期](https://kaisery.github.io/trpl-zh-cn/ch10-00-generics.html)
//!
//! ## 先带走这三件事
//!
//! 1. **泛型是编译期单态化**：`List<T>` 对每个用到的 `T` 生成专用代码，运行时零额外开销（代价是编译变慢/体积变大）。
//! 2. **Trait bound 约束“T 能做什么”**：`fn largest<T: PartialOrd + Copy>(...)`；
//!    `impl Trait` 参数是泛型的语法糖；`dyn Trait` 才是运行时动态分发（下一章/第 17 章）。
//! 3. **生命周期是引用之间的约束**：`fn longest<'a>(x: &'a str, y: &'a str) -> &'a str` 表示返回引用
//!    至少活得和两个输入一样久。生命周期参数**不改变**任何值的实际寿命。
//!
//! ## 代码地图
//!
//! - [`largest`] / [`largest_ref`]：泛型函数、`PartialOrd` 约束、按值 vs 按引用返回。
//! - [`Point`]：泛型结构体；`impl<T>` 与特化 `impl Point<f64>` 的方法差异。
//! - [`Summary`] + [`NewsArticle`] / [`Tweet`]：trait、默认方法、为多个类型实现 trait。
//! - [`notify`] / [`notify_generic`]：`impl Trait` 参数与 `+` 多重约束。
//! - [`returns_summary`]：返回 `impl Summary`（不透明具体类型）。
//! - [`Container`]：关联类型 vs 泛型参数的区别；[`Vec2`]：运算符重载。
//! - [`DisplayList`]：孤儿规则（orphan rule）与 newtype 包装。
//! - [`longest`] / [`longest_any`]：生命周期省略与显式标注；[`lifetime_elision_rules`] 总结三条省略规则。
//!
//! ## 常见坑
//!
//! - **`impl Trait` 参数** 不能使用 turbofish 指定类型；**返回 `impl Trait`** 只能返回同一种具体类型。
//! - 不要一上来就加 `Clone` 约束，先想清楚函数是否需要所有权/复制。
//! - 孤儿规则：只能为“本地类型”实现“外部 trait”，或为“外部类型”实现“本地 trait”。
//!   想给 `Vec<String>` 加 `Display` 是不行的，必须用本地 newtype 包一层。
//!
//! ## 运行
//!
//! `cargo run --bin tour -- 10`；测试：`cargo test trpl::ch10_generics_traits`

use std::fmt;
use std::ops::Add;

/// 在切片中找最大值；空切片返回 `None`。
///
/// `T: PartialOrd + Copy`：既要能比较，又要能按值返回（`Copy`）。
pub fn largest<T: PartialOrd + Copy>(values: &[T]) -> Option<T> {
    let mut iter = values.iter();
    let mut largest = *iter.next()?;
    for &item in iter {
        if item > largest {
            largest = item;
        }
    }
    Some(largest)
}

/// 按引用返回最大值版本：只要求 `PartialOrd`，不要求 `Copy`，返回 `&T`。
pub fn largest_ref<T: PartialOrd>(values: &[T]) -> Option<&T> {
    let mut largest = values.first()?;
    for item in &values[1..] {
        if item > largest {
            largest = item;
        }
    }
    Some(largest)
}

/// 泛型坐标点。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Point<T> {
    /// 横坐标。
    pub x: T,
    /// 纵坐标。
    pub y: T,
}

impl<T> Point<T> {
    /// 泛型关联函数。
    pub const fn new(x: T, y: T) -> Self {
        Self { x, y }
    }

    /// 只读访问 x。
    pub const fn x(&self) -> &T {
        &self.x
    }

    /// 把两个坐标分别映射成新类型。
    pub fn map<U>(self, mut f: impl FnMut(T) -> U) -> Point<U> {
        Point {
            x: f(self.x),
            y: f(self.y),
        }
    }
}

impl Point<f64> {
    /// 只有 `Point<f64>` 才有的方法（特化实现）。
    pub fn distance_from_origin(&self) -> f64 {
        (self.x * self.x + self.y * self.y).sqrt()
    }
}

impl<T: fmt::Display> Point<T> {
    /// 只有可显示的坐标才能格式化。
    pub fn format(&self) -> String {
        format!("({}, {})", self.x, self.y)
    }
}

/// 摘要 trait：带一个必须实现的方法和一个默认方法。
pub trait Summary {
    /// 返回摘要正文。
    fn summarize(&self) -> String;

    /// 默认实现：调用者可以选择覆盖。
    fn short_summary(&self) -> String {
        format!("[摘要] {}", self.summarize())
    }
}

/// 新闻文章。
#[derive(Debug, Clone)]
pub struct NewsArticle {
    /// 标题。
    pub headline: String,
    /// 地点。
    pub location: String,
    /// 作者。
    pub author: String,
}

impl Summary for NewsArticle {
    fn summarize(&self) -> String {
        format!("{}，{}（{}）", self.headline, self.author, self.location)
    }
}

/// 一条推文。
#[derive(Debug, Clone)]
pub struct Tweet {
    /// 用户名。
    pub username: String,
    /// 内容。
    pub content: String,
    /// 回复数。
    pub reply: bool,
    /// 转发数。
    pub retweet: bool,
}

impl Summary for Tweet {
    fn summarize(&self) -> String {
        format!("@{}：{}", self.username, self.content)
    }

    // 覆盖默认方法。
    fn short_summary(&self) -> String {
        format!("[推文] @{}", self.username)
    }
}

/// `impl Trait` 参数：等价于 `fn notify<T: Summary>(item: &T)`。
pub fn notify(item: &impl Summary) -> String {
    format!("Breaking news! {}", item.summarize())
}

/// 多重约束 + `where` 子句。
pub fn notify_generic<T>(item: &T) -> String
where
    T: Summary + fmt::Display,
{
    format!("[{item}] {}", item.short_summary())
}

// 为了让 `notify_generic` 能演示 `Display`，也给 Tweet 实现 Display。
impl fmt::Display for Tweet {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Tweet(@{})", self.username)
    }
}

/// 内部枚举：让 `impl Summary` 的返回值可以来自两种不同具体类型。
///
/// `impl Trait` 返回类型在函数签名里是**一个不透明类型**，因此 `if`/`else` 两个分支
/// 必须给出同一个具体类型；想同时覆盖 `NewsArticle` 和 `Tweet`，要么像这里用枚举
/// 包一层，要么返回 `Box<dyn Summary>`（动态分发，有堆分配）。
enum EitherSummary {
    Article(NewsArticle),
    Tweet(Tweet),
}

impl Summary for EitherSummary {
    fn summarize(&self) -> String {
        match self {
            EitherSummary::Article(article) => article.summarize(),
            EitherSummary::Tweet(tweet) => tweet.summarize(),
        }
    }
}

/// 返回 `impl Summary`：调用方只能看到 Summary 的能力，不知道背后是枚举还是某个具体类型。
///
/// 这里两个分支包装进 `EitherSummary` 后类型一致，因此同一个 `impl Summary` 能在
/// `true`/`false` 两种输入下产生不同内容。
pub fn returns_summary(is_article: bool) -> impl Summary {
    if is_article {
        EitherSummary::Article(NewsArticle {
            headline: String::from("Rust 2024 稳定"),
            location: String::from("线上"),
            author: String::from("Rust 团队"),
        })
    } else {
        EitherSummary::Tweet(Tweet {
            username: String::from("rustlang"),
            content: String::from("Rust 1.100 released"),
            reply: false,
            retweet: true,
        })
    }
}

/// 动态分发版本（第 17 章会深入）：`&dyn Summary` 可以混合不同具体类型。
pub fn summarize_all(items: &[&dyn Summary]) -> Vec<String> {
    items.iter().map(|item| item.summarize()).collect()
}

/// 关联类型示例：`Item` 由实现者决定，方法签名里写 `Self::Item`。
pub trait Container {
    /// 元素类型。
    type Item;

    /// 取第一个元素。
    fn first(&self) -> Option<&Self::Item>;
}

impl<T> Container for Vec<T> {
    type Item = T;

    fn first(&self) -> Option<&Self::Item> {
        <[T]>::first(self)
    }
}

impl<T> Container for [T] {
    type Item = T;

    fn first(&self) -> Option<&Self::Item> {
        <[T]>::first(self)
    }
}

/// 二维向量，演示 `std::ops::Add` 运算符重载。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec2 {
    /// x 分量。
    pub x: f64,
    /// y 分量。
    pub y: f64,
}

impl Add for Vec2 {
    type Output = Vec2;

    fn add(self, rhs: Vec2) -> Self::Output {
        Vec2 {
            x: self.x + rhs.x,
            y: self.y + rhs.y,
        }
    }
}

/// 本地 newtype：绕过孤儿规则，为 `Vec<String>` 提供自定义 `Display`。
pub struct DisplayList(pub Vec<String>);

impl fmt::Display for DisplayList {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[{}]", self.0.join(" | "))
    }
}

/// 生命周期示例：返回的引用与两个输入中**较短**的那个活得一样久。
///
/// 如果去掉 `<'a>`，编译器会报 E0106 “missing lifetime specifier”：
/// 因为它无法知道返回值借用了 `x` 还是 `y`。
pub fn longest<'a>(x: &'a str, y: &'a str) -> &'a str {
    if x.len() >= y.len() { x } else { y }
}

/// 生命周期标注只表达约束，不延长任何值的寿命。
///
/// 这个函数有意展示：两个输入生命周期不同也没关系，返回值的生命周期是两者中较短的那个。
pub fn longest_any<'a, 'b>(x: &'a str, y: &'b str) -> &'a str
where
    'b: 'a,
{
    if x.len() >= y.len() { x } else { y }
}

/// 把三个生命周期规则写成可测试的数据，方便记忆。
pub fn lifetime_elision_rules() -> [&'static str; 3] {
    [
        "每个输入引用都有自己的生命周期参数",
        "只有一个输入引用时，输出生命周期默认等于它",
        "有 &self / &mut self 时，输出生命周期默认等于 self 的生命周期",
    ]
}

/// 演示。
pub fn demo() {
    println!("[ch10] largest([1, 9, 3]) = {:?}", largest(&[1, 9, 3]));
    println!(
        "[ch10] largest([\"a\", \"zz\", \"bbb\"]) = {:?}",
        largest(&["a", "zz", "bbb"])
    );
    println!(
        "[ch10] largest_ref = {:?}",
        largest_ref(&[String::from("aa"), String::from("b")])
    );

    let p = Point::new(3.0_f64, 4.0_f64);
    println!(
        "[ch10] point = {}，到原点距离 = {:.1}",
        p.format(),
        p.distance_from_origin()
    );
    let ints = Point::new(1_i32, 2).map(|value| value * 10);
    println!("[ch10] mapped point = {ints:?}");

    let article = NewsArticle {
        headline: String::from("Rust 1.100 发布"),
        location: String::from("线上"),
        author: String::from("Rust 团队"),
    };
    let tweet = Tweet {
        username: String::from("rustlang"),
        content: String::from("Rust 1.100 released"),
        reply: false,
        retweet: true,
    };
    println!("[ch10] notify = {}", notify(&article));
    println!("[ch10] notify_generic = {}", notify_generic(&tweet));
    println!(
        "[ch10] returns_summary(true) = {}",
        returns_summary(true).short_summary()
    );
    println!(
        "[ch10] returns_summary(false) = {}",
        returns_summary(false).short_summary()
    );
    println!(
        "[ch10] summarize_all = {:?}",
        summarize_all(&[&article, &tweet])
    );

    assert_eq!(
        Vec2 { x: 1.0, y: 2.0 } + Vec2 { x: 3.0, y: 4.0 },
        Vec2 { x: 4.0, y: 6.0 }
    );
    println!(
        "[ch10] DisplayList = {}",
        DisplayList(vec![String::from("a"), String::from("b")])
    );
    println!("[ch10] longest = {:?}", longest("hello", "world!"));
    println!("[ch10] elision rules = {:?}", lifetime_elision_rules());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn largest_works_for_multiple_types() {
        assert_eq!(largest::<i32>(&[]), None);
        assert_eq!(largest(&[1, 5, 3, 2]), Some(5));
        assert_eq!(largest(&['a', 'z', 'm']), Some('z'));
        assert_eq!(largest(&["a", "ccc", "bb"]), Some("ccc"));
        assert_eq!(largest_ref(&[1, 5, 3]), Some(&5));
        assert_eq!(largest_ref::<i32>(&[]), None);
    }

    #[test]
    fn generic_point_methods() {
        let p = Point::new(3.0_f64, 4.0);
        assert_eq!(*p.x(), 3.0);
        assert_eq!(p.distance_from_origin(), 5.0);
        assert_eq!(Point::new(1, 2).format(), "(1, 2)");
        assert_eq!(
            Point::new(1, 2).map(|v| v as f64 * 0.5),
            Point::new(0.5, 1.0)
        );
    }

    #[test]
    fn trait_default_and_override() {
        let article = NewsArticle {
            headline: String::from("H"),
            location: String::from("L"),
            author: String::from("A"),
        };
        assert_eq!(article.summarize(), "H，A（L）");
        assert_eq!(article.short_summary(), "[摘要] H，A（L）");

        let tweet = Tweet {
            username: String::from("u"),
            content: String::from("c"),
            reply: false,
            retweet: false,
        };
        assert_eq!(tweet.summarize(), "@u：c");
        assert_eq!(tweet.short_summary(), "[推文] @u");
    }

    #[test]
    fn impl_trait_and_dyn_dispatch() {
        assert!(notify(&returns_summary(true)).starts_with("Breaking news! Rust"));
        assert!(notify(&returns_summary(false)).starts_with("Breaking news! @rustlang"));
        let article = NewsArticle {
            headline: String::from("H"),
            location: String::from("L"),
            author: String::from("A"),
        };
        let tweet = Tweet {
            username: String::from("u"),
            content: String::from("c"),
            reply: false,
            retweet: false,
        };
        let all = summarize_all(&[&article, &tweet]);
        assert_eq!(all, vec!["H，A（L）", "@u：c"]);
    }

    #[test]
    fn associated_type_container() {
        let v = vec![String::from("first"), String::from("second")];
        assert_eq!(v.first().map(String::as_str), Some("first"));
        let slice: &[i32] = &[10, 20];
        assert_eq!(Container::first(slice), Some(&10));
    }

    #[test]
    fn operator_overload_and_newtype_display() {
        let sum = Vec2 { x: 1.0, y: 2.0 } + Vec2 { x: 3.0, y: 4.0 };
        assert_eq!(sum, Vec2 { x: 4.0, y: 6.0 });
        assert_eq!(
            DisplayList(vec![String::from("a"), String::from("b")]).to_string(),
            "[a | b]"
        );
    }

    #[test]
    fn lifetime_examples_compile_and_work() {
        let a = String::from("short");
        let len = {
            let b = String::from("a much longer string");
            let result = longest(&a, &b);
            assert_eq!(result, "a much longer string");
            // `result` 借用了 b；这里返回长度而不是引用，
            // 否则 b 离开作用域后 result 会变成悬垂引用（E0597）。
            result.len()
        };
        assert_eq!(len, 20);

        let outer = String::from("outer");
        let inner = String::from("inner!");
        // longest_any 返回两个输入中更长的那一个（"inner!" 6 字节 > "outer" 5 字节）；
        // 约束 'b: 'a 保证 inner 活得至少和 outer 一样久，因此把 &'b str 当 &'a str 返回是安全的。
        assert_eq!(longest_any(&outer, &inner), "inner!");
        assert_eq!(longest_any(&outer, &outer), "outer");
    }
}
