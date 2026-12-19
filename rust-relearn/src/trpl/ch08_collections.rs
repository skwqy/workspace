//! # TRPL 第 8 章 · 常见集合
//!
//! **对应阅读**：[常见集合](https://kaisery.github.io/trpl-zh-cn/ch08-00-common-collections.html)
//!
//! ## 先带走这三件事
//!
//! 1. `Vec<T>` 是**连续堆内存 + 长度 + 容量**。越界用 `v[i]` 会 panic；不确定是否存在时用 `v.get(i)`。
//! 2. `String` 本质是 UTF-8 字节的 `Vec<u8>` 封装：**不能按字符下标 `s[0]` 切片**，要用 `chars()` /
//!    `char_indices()` 找字节边界，再 `&s[a..b]`。
//! 3. `HashMap<K, V>` 用 `entry(key).or_insert(...)` 一次查找完成“没有就插入”；键必须 `Eq + Hash`。
//!
//! ## 代码地图
//!
//! - [`Vec`] 用法：`push` / `pop` / `get` / `iter_mut` / `retain` / `extend`。
//! - [`utf8_facts`]、[`slice_chars`]：UTF-8 字节、标量值、字符切片的安全做法。
//! - [`count_words`]、[`group_by_initial`]：`HashMap` / `BTreeMap` 的 `entry` API。
//! - [`median_and_mode`]：Vec + HashMap + 排序的综合练习（第 8 章课后题）。
//! - [`pig_latin`]：String 的 Unicode 感知变换练习。
//!
//! ## 常见坑
//!
//! - `let first = &v[0]; v.push(1);` 报 E0502：`push` 可能需要扩容/移动，而 `first` 还借着旧内存。
//!   解决方法：先把值读出来（`let first = v[0];` 对 `Copy` 类型），或缩小借用范围。
//! - `String::len()` 返回**字节数**，不是字符数：`"你好".len() == 6`，`"你好".chars().count() == 2`。
//! - `HashMap` 迭代顺序不确定；需要稳定顺序用 `BTreeMap`，或先排序键。
//!
//! ## 运行
//!
//! `cargo run --bin tour -- 08`；测试：`cargo test trpl::ch08_collections`

use std::collections::{BTreeMap, HashMap};

/// `Vec` 的常用操作演示，返回操作后的向量。
pub fn vec_tour() -> Vec<i32> {
    let mut v: Vec<i32> = Vec::new();
    v.push(10);
    v.push(20);
    // 用 extend 接入任何 IntoIterator（这里是数组）。
    v.extend([30, 41, 51]); // [10, 20, 30, 41, 51]
    // 越界访问用 get 得到 Option，这里返回 None。
    assert_eq!(v.get(99), None);
    // 对每个元素可变借用并修改（连续内存局部性好）。
    for item in &mut v {
        *item += 1; // [11, 21, 31, 42, 52]
    }
    // 只保留偶数：[42, 52]
    v.retain(|value| value % 2 == 0);
    // pop 从末尾弹出 52，剩下 [42]
    assert_eq!(v.pop(), Some(52));
    v
}

/// UTF-8 字符串的三个视角：字节、标量值（`char`）、字符边界。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Utf8Facts {
    /// UTF-8 字节数（`str::len`）。
    pub bytes: usize,
    /// Unicode 标量值个数（`chars().count()`）。
    pub chars: usize,
    /// 每个字符的起始字节位置（`char_indices`）。
    pub byte_offsets: [usize; 4],
}

/// 统计字符串的字节/字符信息（取前 4 个字符的字节偏移，不足补 `usize::MAX`）。
pub fn utf8_facts(s: &str) -> Utf8Facts {
    let mut byte_offsets = [usize::MAX; 4];
    for (slot, (offset, _)) in byte_offsets.iter_mut().zip(s.char_indices()) {
        *slot = offset;
    }
    Utf8Facts {
        bytes: s.len(),
        chars: s.chars().count(),
        byte_offsets,
    }
}

/// 第 `n` 个字符（从 0 开始）对应的**起始字节下标**；`n == chars().count()` 时返回 `s.len()`。
pub fn char_start_byte(s: &str, char_index: usize) -> Option<usize> {
    if char_index == s.chars().count() {
        return Some(s.len());
    }
    s.char_indices()
        .nth(char_index)
        .map(|(byte_index, _)| byte_index)
}

/// 按**字符下标**切片 `[start, end)`；下标越界或 `start > end` 返回 `None`。
///
/// 这是比 `&s[start..end]` 更安全的入门写法：确保切点总在 UTF-8 字符边界上。
pub fn slice_chars(s: &str, start: usize, end: usize) -> Option<&str> {
    if start > end {
        return None;
    }
    let start_byte = char_start_byte(s, start)?;
    let end_byte = char_start_byte(s, end)?;
    Some(&s[start_byte..end_byte])
}

/// 第 `n` 个字符（Unicode 标量值），越界返回 `None`。
pub fn nth_char(s: &str, n: usize) -> Option<char> {
    s.chars().nth(n)
}

/// 统计一行文本中每个单词出现次数（小写、去掉首尾标点）。
///
/// `HashMap` 的键拥有自己的 `String`：这样返回的 map 不依赖输入的 `text` 生命周期。
pub fn count_words(text: &str) -> HashMap<String, usize> {
    let mut counts = HashMap::new();
    for raw in text.split_whitespace() {
        let word = raw
            .trim_matches(|ch: char| !ch.is_alphanumeric())
            .to_lowercase();
        if word.is_empty() {
            continue;
        }
        // 一次哈希：没有就插入 0，再 +1。
        *counts.entry(word).or_insert(0) += 1;
    }
    counts
}

/// 按首字母分组；用 `BTreeMap` 保证字母序（演示 `entry().or_default()`）。
pub fn group_by_initial(words: &[&str]) -> BTreeMap<char, Vec<String>> {
    let mut groups: BTreeMap<char, Vec<String>> = BTreeMap::new();
    for word in words {
        let Some(first) = word.chars().next() else {
            continue;
        };
        groups
            .entry(first.to_ascii_lowercase())
            .or_default()
            .push((*word).to_owned());
    }
    groups
}

/// 第 8 章综合练习：返回中位数与出现次数最多的数（并列时取较小值）。
///
/// 空切片返回 `None`。中位数对偶数长度取中间两个数的平均。
pub fn median_and_mode(values: &[i32]) -> Option<(i32, f64)> {
    if values.is_empty() {
        return None;
    }
    let mut sorted = values.to_vec();
    sorted.sort_unstable();
    let mid = sorted.len() / 2;
    let median = if sorted.len() % 2 == 1 {
        sorted[mid] as f64
    } else {
        (sorted[mid - 1] as f64 + sorted[mid] as f64) / 2.0
    };

    let mut counts: HashMap<i32, usize> = HashMap::new();
    for &value in values {
        *counts.entry(value).or_insert(0) += 1;
    }
    // 先按次数降序，再按数值升序：并列时较小的值在前。
    let mode = counts
        .into_iter()
        .max_by(|(value_a, count_a), (value_b, count_b)| {
            count_a.cmp(count_b).then_with(|| value_b.cmp(value_a))
        })
        .map(|(value, _)| value)?;
    Some((mode, median))
}

/// 第 8 章练习：把单词转成 Pig Latin（元音开头加 `-hay`，否则把首字母移到末尾再加 `-ay`）。
///
/// 注意用 `chars()` 而不是按字节切：对 ASCII 与多字节字符都安全。
pub fn pig_latin(word: &str) -> String {
    let Some(first) = word.chars().next() else {
        return String::new();
    };
    if matches!(
        first,
        'a' | 'e' | 'i' | 'o' | 'u' | 'A' | 'E' | 'I' | 'O' | 'U'
    ) {
        return format!("{word}-hay");
    }
    let rest: String = word.chars().skip(1).collect();
    format!("{rest}-{first}ay")
}

/// 演示。
pub fn demo() {
    println!("[ch08] vec_tour = {:?}", vec_tour());

    let text = "你好, Rust 世界";
    let facts = utf8_facts(text);
    println!("[ch08] {:?} 的视角 = {facts:?}", text);
    println!("[ch08] 前 2 个字符 = {:?}", slice_chars(text, 0, 2));
    println!("[ch08] 第 2 个字符 = {:?}", nth_char(text, 2));

    let counts = count_words("the quick brown fox jumps over the lazy dog the end");
    let mut pairs: Vec<_> = counts
        .iter()
        .map(|(word, count)| (word.as_str(), *count))
        .collect();
    pairs.sort_unstable();
    println!("[ch08] count_words = {pairs:?}");

    let groups = group_by_initial(&["rust", "Rocket", "tokio", "serde", "anyhow"]);
    println!("[ch08] group_by_initial = {groups:?}");
    println!(
        "[ch08] median_and_mode([3,1,4,1,5,9,2,6]) = {:?}",
        median_and_mode(&[3, 1, 4, 1, 5, 9, 2, 6])
    );
    println!("[ch08] pig_latin(\"rust\") = {:?}", pig_latin("rust"));
    println!("[ch08] pig_latin(\"apple\") = {:?}", pig_latin("apple"));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vec_operations_and_slicing() {
        assert_eq!(vec_tour(), vec![42]);
        let mut v = vec![1, 2, 3, 4, 5];
        let slice = &v[1..4];
        assert_eq!(slice, &[2, 3, 4]);
        // slice 最后一次使用之后，才能再可变借用 v（NLL）。
        v.push(6);
        assert_eq!(v.len(), 6);
    }

    #[test]
    fn utf8_and_char_slices() {
        let text = "你好, Rust 世界";
        let facts = utf8_facts(text);
        assert_eq!(facts.bytes, text.len());
        assert_eq!(facts.chars, "你好, Rust 世界".chars().count());
        assert_eq!(facts.chars, 11);
        assert_eq!(facts.byte_offsets[0], 0);
        assert_eq!(facts.byte_offsets[1], 3);
        assert_eq!(facts.byte_offsets[2], 6);
        assert_eq!(nth_char("你好", 1), Some('好'));
        assert_eq!(nth_char("你好", 2), None);
        assert_eq!(slice_chars("你好, Rust", 0, 2), Some("你好"));
        assert_eq!(slice_chars("你好", 1, 2), Some("好"));
        assert_eq!(slice_chars("你好", 2, 2), Some(""));
        assert_eq!(slice_chars("你好", 2, 1), None);
        assert_eq!(slice_chars("你好", 0, 3), None);
    }

    #[test]
    fn word_counts_lowercase_and_strip_punctuation() {
        let text = "The cat, the dog! THE end.";
        let counts = count_words(text);
        assert_eq!(counts.get("the"), Some(&3));
        assert_eq!(counts.get("cat"), Some(&1));
        assert_eq!(counts.get("dog"), Some(&1));
        assert_eq!(counts.get("end"), Some(&1));
        assert_eq!(counts.get("missing"), None);
    }

    #[test]
    fn map_entry_and_btreemap_ordering() {
        let mut counts = HashMap::new();
        for word in ["a", "b", "a"] {
            *counts.entry(word).or_insert(0) += 1;
        }
        assert_eq!(counts["a"], 2);
        *counts.entry("b").or_insert(0) += 10;
        assert_eq!(counts["b"], 11);

        let groups = group_by_initial(&["Rust", "rocket", "tokio", "anyhow", "serde", ""]);
        let keys: Vec<char> = groups.keys().copied().collect();
        assert_eq!(keys, vec!['a', 'r', 's', 't']);
        assert_eq!(
            groups[&'r'].iter().map(String::as_str).collect::<Vec<_>>(),
            vec!["Rust", "rocket"]
        );
    }

    #[test]
    fn median_and_mode_cases() {
        assert_eq!(median_and_mode(&[]), None);
        assert_eq!(median_and_mode(&[3, 1, 2]), Some((1, 2.0)));
        assert_eq!(median_and_mode(&[1, 2, 3, 4]), Some((1, 2.5)));
        assert_eq!(median_and_mode(&[5, 5, 2, 2, 9]), Some((2, 5.0)));
        assert_eq!(median_and_mode(&[7]), Some((7, 7.0)));
    }

    #[test]
    fn pig_latin_examples() {
        assert_eq!(pig_latin(""), "");
        assert_eq!(pig_latin("apple"), "apple-hay");
        assert_eq!(pig_latin("first"), "irst-fay");
        assert_eq!(pig_latin("你好"), "好-你ay");
    }
}
