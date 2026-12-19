//! # TRPL 第 2 章 · 猜数字游戏
//!
//! **对应阅读**：[猜数字游戏](https://kaisery.github.io/trpl-zh-cn/ch02-00-guessing-game-tutorial.html)
//!
//! ## 先带走这三件事
//!
//! 1. `String::new()` + `stdin().read_line(&mut input)`：**可变借用**让函数把结果写进你的 `String`。
//! 2. `input.trim().parse::<u32>()` 返回 `Result`；`match` 必须穷尽 `Ok` / `Err`，用 `continue` 处理坏输入。
//! 3. `loop` 可以用 `break 值` 产出结果；比较用 `std::cmp::Ordering::{Less, Equal, Greater}`。
//!
//! ## 和原书的差异
//!
//! 原书用 `rand` crate 生成随机数。为了保持**零第三方依赖、离线可编译**，这里写了一个极小的
//! 线性同余伪随机数生成器 [`SmallRng`]；它只用于教学，**不能用于密码学或安全场景**。
//!
//! ## 代码地图
//!
//! - [`GuessOutcome`]：一次猜测的结果枚举。
//! - [`GuessingGame`]：把状态（秘密数字、次数）收进结构体，方法只做一件事。
//! - [`parse_guess`]：把用户输入解析成合法数字，演示 `Result` 与 `?`。
//! - [`SmallRng`]：无依赖的伪随机数（第 3 章 `wrapping_mul` 的实际用途）。
//!
//! ## 运行
//!
//! - 演示：`cargo run --bin tour -- 02`（非交互，模拟几次猜测）
//! - 真正可玩的交互版：`cargo run --example guessing_game`
//! - 测试：`cargo test trpl::ch02_guessing_game`

use std::cmp::Ordering;
use std::time::{SystemTime, UNIX_EPOCH};

/// 一次猜测的结果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GuessOutcome {
    /// 猜小了。
    TooSmall,
    /// 猜大了。
    TooLarge,
    /// 猜中，`attempts` 是第几次猜中。
    Correct { attempts: u32 },
    /// 超出 `1..=max` 的合法范围（不算一次有效猜测）。
    OutOfRange,
}

/// 猜数字游戏的状态机。
///
/// 把 `secret` 和 `attempts` 放进结构体，而不是散落的局部变量，是第 5 章“用结构体组织数据”的预演。
#[derive(Debug, Clone)]
pub struct GuessingGame {
    secret: u32,
    max: u32,
    attempts: u32,
}

impl GuessingGame {
    /// 创建一局游戏，`secret` 必须落在 `1..=max` 内。
    ///
    /// # Panics
    ///
    /// 若 `secret` 为 0 或大于 `max`，会 panic——调用方给的参数违反了不变量。
    pub fn new(secret: u32, max: u32) -> Self {
        assert!(max >= 1, "上限至少为 1");
        assert!((1..=max).contains(&secret), "秘密数字必须在 1..={max} 之间");
        Self {
            secret,
            max,
            attempts: 0,
        }
    }

    /// 用伪随机数创建一局，范围为 `1..=max`。
    pub fn with_rng(max: u32, rng: &mut SmallRng) -> Self {
        assert!(max >= 1, "上限至少为 1");
        let secret = rng.next_u32() % max + 1;
        Self::new(secret, max)
    }

    /// 当前已经进行过的有效猜测次数。
    pub fn attempts(&self) -> u32 {
        self.attempts
    }

    /// 合法的上限。
    pub fn max(&self) -> u32 {
        self.max
    }

    /// 猜一次。合法范围内的猜测会增加次数；越界不计数。
    pub fn guess(&mut self, value: u32) -> GuessOutcome {
        if !(1..=self.max).contains(&value) {
            return GuessOutcome::OutOfRange;
        }
        self.attempts += 1;
        match value.cmp(&self.secret) {
            Ordering::Less => GuessOutcome::TooSmall,
            Ordering::Greater => GuessOutcome::TooLarge,
            Ordering::Equal => GuessOutcome::Correct {
                attempts: self.attempts,
            },
        }
    }
}

/// 把一行用户输入解析为 `1..=max` 内的数字。
///
/// 为什么返回 `Result` 而不是直接 `unwrap()`？
/// 因为用户的输入是**可预期的失败**，不是程序 bug。返回错误让调用方决定“继续循环”还是“退出”。
pub fn parse_guess(raw: &str, max: u32) -> Result<u32, String> {
    let value: u32 = raw
        .trim()
        .parse()
        .map_err(|_| format!("`{}` 不是合法的整数", raw.trim()))?;
    if !(1..=max).contains(&value) {
        return Err(format!("请输入 1 到 {max} 之间的整数"));
    }
    Ok(value)
}

/// 教学用 32 位线性同余伪随机数生成器（LCG）。
///
/// 递推式：`state = state * 1664525 + 1013904223 (mod 2^32)`。
/// 注意这里是**故意溢出**的乘法/加法，用 `wrapping_*` 明确告诉编译器“我要模 2^32”。
/// 再次强调：它不是安全随机数，只适合游戏/教学。
#[derive(Debug, Clone)]
pub struct SmallRng {
    state: u32,
}

impl SmallRng {
    /// 用给定种子创建。
    pub fn new(seed: u32) -> Self {
        // 种子为 0 也能工作，但换个常数让初始序列更分散。
        Self {
            state: seed ^ 0x9E37_79B9,
        }
    }

    /// 用当前时间与进程号混合出种子。
    pub fn from_time() -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |duration| duration.as_nanos() as u64);
        let seed = (nanos as u32) ^ ((nanos >> 32) as u32) ^ std::process::id();
        Self::new(seed)
    }

    /// 生成下一个 `u32`。
    pub fn next_u32(&mut self) -> u32 {
        self.state = self
            .state
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        self.state
    }
}

/// 第 2 章演示：不读 stdin，直接模拟一局。
pub fn demo() {
    let mut rng = SmallRng::new(2026);
    let mut game = GuessingGame::with_rng(100, &mut rng);
    println!("[ch02] 秘密数字已生成（1..=100），模拟猜测：50、25、12、越界的 0……");
    // 用二分法自动猜，展示 enum 匹配与循环。
    let (mut low, mut high) = (1, game.max());
    loop {
        let mid = low + (high - low) / 2;
        let outcome = game.guess(mid);
        println!("[ch02] 猜 {mid} -> {outcome:?}");
        match outcome {
            GuessOutcome::TooSmall => low = mid + 1,
            GuessOutcome::TooLarge => high = mid - 1,
            GuessOutcome::Correct { attempts } => {
                println!("[ch02] 共猜了 {attempts} 次");
                break;
            }
            GuessOutcome::OutOfRange => unreachable!("二分法不会越界"),
        }
    }
    println!("[ch02] 越界输入 0 的结果：{:?}", game.guess(0));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guess_reports_direction_and_counts() {
        let mut game = GuessingGame::new(42, 100);
        assert_eq!(game.guess(10), GuessOutcome::TooSmall);
        assert_eq!(game.guess(90), GuessOutcome::TooLarge);
        assert_eq!(game.guess(42), GuessOutcome::Correct { attempts: 3 });
        assert_eq!(game.attempts(), 3);
    }

    #[test]
    fn out_of_range_does_not_count() {
        let mut game = GuessingGame::new(7, 10);
        assert_eq!(game.guess(0), GuessOutcome::OutOfRange);
        assert_eq!(game.guess(11), GuessOutcome::OutOfRange);
        assert_eq!(game.attempts(), 0);
    }

    #[test]
    fn parse_guess_accepts_trimmed_number_and_rejects_junk() {
        assert_eq!(parse_guess("  42 \n", 100), Ok(42));
        assert_eq!(
            parse_guess("0", 100),
            Err("请输入 1 到 100 之间的整数".into())
        );
        assert_eq!(
            parse_guess("101", 100),
            Err("请输入 1 到 100 之间的整数".into())
        );
        assert!(parse_guess("abc", 100).is_err());
        assert!(parse_guess("-1", 100).is_err());
    }

    #[test]
    fn rng_is_deterministic_for_same_seed() {
        let mut a = SmallRng::new(7);
        let mut b = SmallRng::new(7);
        let seq_a: Vec<u32> = (0..5).map(|_| a.next_u32()).collect();
        let seq_b: Vec<u32> = (0..5).map(|_| b.next_u32()).collect();
        assert_eq!(seq_a, seq_b);
    }

    #[test]
    fn with_rng_stays_in_range() {
        let mut rng = SmallRng::new(1);
        for _ in 0..100 {
            let game = GuessingGame::with_rng(6, &mut rng);
            assert!((1..=6).contains(&game.secret));
        }
    }

    #[test]
    #[should_panic(expected = "秘密数字必须在")]
    fn secret_zero_panics() {
        let _ = GuessingGame::new(0, 100);
    }
}
