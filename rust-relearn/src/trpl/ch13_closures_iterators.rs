//! # TRPL 第 13 章 · 闭包、迭代器与函数式特性
//!
//! **对应阅读**：[函数式语言特性：迭代器与闭包](https://kaisery.github.io/trpl-zh-cn/ch13-00-functional-features.html)
//!
//! ## 先带走这三件事
//!
//! 1. **闭包 = 可以捕获环境的匿名函数**。按捕获方式自动实现 `Fn`（只读）/ `FnMut`（可写）/ `FnOnce`（取得所有权）。
//!    其中 `Fn: FnMut: FnOnce`，约束越宽松，调用者能传的闭包越多。
//! 2. **迭代器是惰性的**：`map` / `filter` 只包装，不执行；必须用消费器（`collect` / `sum` / `for` / `next`）才驱动。
//! 3. 迭代器适配器通常零成本抽象：编译器内联后大致等价于手写循环；需要提前结束时用 `break` / `find` / `any`。
//!
//! ## 代码地图
//!
//! - [`Cacher`]：闭包作为结构体字段（`T: Fn(u32) -> u32`），模拟记忆化（只缓存一个值）。
//! - [`make_adder`]：`move` 闭包返回 `impl Fn`；[`consume_with`]：`FnOnce` 消耗捕获值。
//! - [`Counter`]：为自定义类型实现 `Iterator`，以及 `zip / map / filter / sum` 链式组合。
//! - [`lazy_demo`]：用 `Cell` 观察“迭代器适配器在消费前不执行”。
//! - [`iter_showcase`]：`filter_map` / `flat_map` / `enumerate` / `take_while` / `fold` / `collect::<Result<...>>`。
//!
//! ## 常见坑
//!
//! - 闭包返回时若捕获局部变量，要 `move`；否则编译器会提示“closure may outlive borrowed value”。
//! - `iter()` 产出 `&T`，`iter_mut()` 产出 `&mut T`，`into_iter()` 消耗集合产出 `T`（对 `Vec<T>`）。
//! - `collect()` 的目标类型常需标注：`let v: Vec<_> = iter.collect();` 或 `iter.collect::<Vec<_>>()`。
//! - 多个 `collect::<Result<Vec<_>, _>>()`：迭代 `Result` 时遇到第一个 `Err` 就停止。
//!
//! ## 运行
//!
//! `cargo run --bin tour -- 13`；测试：`cargo test trpl::ch13_closures_iterators`

use std::cell::Cell;

/// 只缓存一次计算的闭包包装器（TRPL 的 `Cacher` 简化版）。
///
/// 注意它只适合“同一个参数只算一次”的演示；真实记忆化需要 `HashMap<u32, u32>`。
pub struct Cacher<T>
where
    T: Fn(u32) -> u32,
{
    calculation: T,
    value: Option<u32>,
}

impl<T> Cacher<T>
where
    T: Fn(u32) -> u32,
{
    /// 用给定闭包创建。
    pub fn new(calculation: T) -> Self {
        Self {
            calculation,
            value: None,
        }
    }

    /// 第一次调用执行闭包并记住结果；之后直接返回缓存。
    pub fn value(&mut self, arg: u32) -> u32 {
        match self.value {
            Some(value) => value,
            None => {
                let computed = (self.calculation)(arg);
                self.value = Some(computed);
                computed
            }
        }
    }
}

/// 返回一个 `move` 闭包：`delta` 被移动进闭包，闭包活得比函数栈帧久也没问题。
pub fn make_adder(delta: i32) -> impl Fn(i32) -> i32 {
    move |value| value + delta
}

/// `FnOnce` 示例：闭包取得捕获值的所有权，因此最多只能调用一次。
pub fn consume_with<F: FnOnce() -> String>(f: F) -> String {
    let text = f();
    // 下面这行无法编译：`f` 是 FnOnce，所有权已经被上方的调用消耗。
    // let again = f();
    text
}

/// 自定义迭代器：`1..=end` 的计数器。
#[derive(Debug, Clone)]
pub struct Counter {
    next: u32,
    end: u32,
}

impl Counter {
    /// 创建 `[start, end]` 闭区间计数器；`start > end` 时为空迭代器。
    pub fn new(start: u32, end: u32) -> Self {
        Self { next: start, end }
    }
}

impl Iterator for Counter {
    type Item = u32;

    fn next(&mut self) -> Option<Self::Item> {
        if self.next > self.end {
            None
        } else {
            let current = self.next;
            self.next += 1;
            Some(current)
        }
    }
}

/// 迭代器惰性演示：返回（消费前是否调用过闭包，消费后是否调用过，收集结果）。
pub fn lazy_demo() -> (bool, bool, Vec<i32>) {
    let called = Cell::new(false);
    let mut iter = (0..3).map(|value| {
        called.set(true);
        value * 2
    });
    let before = called.get();
    let collected: Vec<i32> = iter.by_ref().collect();
    let after = called.get();
    (before, after, collected)
}

/// 演示常见适配器/消费器。
pub fn iter_showcase() -> Vec<String> {
    let numbers = [1, 2, 3, 4, 5, 6];
    let doubled_even: Vec<i32> = numbers
        .iter()
        .filter(|&&value| value % 2 == 0)
        .map(|&value| value * 2)
        .collect();

    let words = ["alpha", "beta", "gamma"];
    let indexed: Vec<String> = words
        .iter()
        .enumerate()
        .map(|(index, word)| format!("{index}:{word}"))
        .collect();

    // 求和用 `sum()`；等价的 reduce 写法是 `.fold(0, |acc, value| acc + value)`。
    let sum: i32 = numbers.iter().copied().sum();

    // 解析字符串：遇到第一个坏值就返回 Err。
    let parsed: Result<Vec<i32>, _> = ["1", "2", "x", "4"]
        .iter()
        .map(|s| s.parse::<i32>())
        .collect();
    let parse_summary = match parsed {
        Ok(values) => format!("ok:{values:?}"),
        Err(error) => format!("err:{error}"),
    };

    vec![
        format!("doubled_even={doubled_even:?}"),
        format!("indexed={indexed:?}"),
        format!("sum={sum}"),
        format!("parse={parse_summary}"),
    ]
}

/// 演示。
pub fn demo() {
    let mut expensive = Cacher::new(|num| {
        println!("[ch13] 正在计算 {num} * 10（只应出现一次）");
        num * 10
    });
    println!("[ch13] Cacher first = {}", expensive.value(5));
    println!("[ch13] Cacher second = {}", expensive.value(999));
    println!("[ch13] lazy = {:?}", lazy_demo());
    println!("[ch13] make_adder(7)(35) = {}", make_adder(7)(35));
    let owned = String::from("moved into closure");
    println!("[ch13] consume_with = {:?}", consume_with(move || owned));

    let counter_sum: u32 = Counter::new(1, 6)
        .zip(Counter::new(1, 4))
        .map(|(a, b)| a * b)
        .filter(|product| product % 2 == 0)
        .sum();
    println!("[ch13] Counter chain sum = {counter_sum}");
    for line in iter_showcase() {
        println!("[ch13] {line}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cacher_runs_once() {
        let calls = Cell::new(0);
        let mut cacher = Cacher::new(|value| {
            calls.set(calls.get() + 1);
            value * 2
        });
        assert_eq!(cacher.value(10), 20);
        assert_eq!(cacher.value(100), 20); // 仍返回第一次的缓存
        assert_eq!(calls.get(), 1);
    }

    #[test]
    fn closures_capture_by_move_and_fn_once() {
        let add = make_adder(-3);
        assert_eq!(add(10), 7);
        assert_eq!(add(7), 4);

        let text = String::from("owned by closure");
        let result = consume_with(move || text);
        assert_eq!(result, "owned by closure");
    }

    #[test]
    fn custom_iterator_and_adapters() {
        let values: Vec<u32> = Counter::new(1, 3).collect();
        assert_eq!(values, vec![1, 2, 3]);
        assert_eq!(Counter::new(4, 2).count(), 0);

        let sum: u32 = Counter::new(1, 6)
            .zip(Counter::new(1, 4))
            .map(|(a, b)| a * b)
            .filter(|product| product % 2 == 0)
            .sum();
        assert_eq!(sum, 20);
    }

    #[test]
    fn adapters_are_lazy_until_consumed() {
        let (before, after, collected) = lazy_demo();
        assert!(!before);
        assert!(after);
        assert_eq!(collected, vec![0, 2, 4]);
    }

    #[test]
    fn collect_result_short_circuits_on_first_error() {
        let parsed: Result<Vec<i32>, _> = ["1", "2", "x", "4"]
            .iter()
            .map(|s| s.parse::<i32>())
            .collect();
        assert!(parsed.is_err());

        let ok: Result<Vec<i32>, _> = ["1", "2", "3"].iter().map(|s| s.parse::<i32>()).collect();
        assert_eq!(ok, Ok(vec![1, 2, 3]));
    }

    #[test]
    fn showcase_strings_are_stable() {
        let lines = iter_showcase();
        assert!(lines[0].contains("doubled_even=[4, 8, 12]"));
        assert!(lines[1].contains("0:alpha"));
        assert!(lines[2].contains("sum=21"));
        assert!(lines[3].starts_with("parse=err:"));
    }
}
