//! # Nomicon 04 · Type Conversions（强制转换、`as`、`From`/`Into`、`Deref`、`transmute`）
//!
//! **对应阅读**：[Type Conversions](https://nomicon.purewhite.io/conversions.html)、
//! [Coercions](https://nomicon.purewhite.io/coercions.html)、[Dot Operator](https://nomicon.purewhite.io/dot-operator.html)、[Cast](https://nomicon.purewhite.io/cast.html)、[Transmute](https://nomicon.purewhite.io/transmute.html)
//!
//! ## 先带走这三件事
//!
//! 1. **隐式强制转换（coercion）**只发生在明确的位置（函数传参、赋值、返回值等）：
//!    `&mut T -> &T`、`&T -> *const T`、`Deref` 解引用强制转换、函数项 -> 函数指针、数组 -> 切片等。
//!    **数值类型之间不会隐式转换**，必须 `as` 或 `From`/`TryFrom`。
//! 2. **`From` / `Into` 无损、`TryFrom` / `TryInto` 可失败**；优先实现 `From`（自动得到 `Into`）。
//!    `as` 是“原始”转换：整数截断、符号重解释、浮点转整数饱和、`u8 as char` 等，必须知道每种规则。
//! 3. **`transmute` 是 `unsafe` 的按位重解释**：要求大小相同，且目标类型的**每个位模式都合法**；
//!    有更安全替代时（`to_bits` / `from_bits` / `to_ne_bytes` / `as`）就不要用它。
//!
//! ## 代码地图
//!
//! - [`Celsius`] / [`Fahrenheit`]：`From` 实现与 `Into` 自动获得；[`to_fahrenheit`] 泛型转换。
//! - [`EvenNumber`]：`TryFrom<i32> for EvenNumber` 与 `From<EvenNumber> for i32`（newtype 绕开孤儿规则）。
//! - [`Shell`]：`Deref` 与点号运算符自动解引用；`shell.len()` 实际调用的是 `String` 的方法（经 `Deref` 强制转换）。
//! - [`cast_summary`]：`as` 的五种典型行为。
//! - [`transmute_demo`]：两个安全（但仍然不推荐滥用）的 `transmute` 例子，并给出安全替代。
//! - [`double_chars`]：`AsRef<str>` 泛型参数。
//!
//! ## 点号运算符的查找顺序（简化）
//!
//! 对 `receiver.method()`，编译器依次尝试：`T`、`&T`、`&mut T`，然后沿 `Deref` 链继续；
//! 每一步先找**固有方法**再找 trait 方法（多候选时要求显式消歧，如 `Trait::method(&x)`）。
//!
//! ## 运行
//!
//! `cargo run --bin tour -- nomicon 04`；测试：`cargo test nomicon::n04_conversions`

use std::fmt;
use std::ops::Deref;
use std::str::FromStr;

/// 摄氏温度。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Celsius(pub f64);

/// 华氏温度。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Fahrenheit(pub f64);

impl From<Celsius> for Fahrenheit {
    fn from(value: Celsius) -> Self {
        Fahrenheit(value.0 * 9.0 / 5.0 + 32.0)
    }
}

impl From<Fahrenheit> for Celsius {
    fn from(value: Fahrenheit) -> Self {
        Celsius((value.0 - 32.0) * 5.0 / 9.0)
    }
}

/// 任何能转成 `Fahrenheit` 的类型都可以传进来（`Into` 自动由 `From` 得到）。
pub fn to_fahrenheit<T: Into<Fahrenheit>>(temperature: T) -> Fahrenheit {
    temperature.into()
}

/// 偶数 newtype：只能在构造时保证“值为偶数”这个不变量。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EvenNumber(i32);

/// 不是偶数的错误。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NotEven(pub i32);

impl fmt::Display for NotEven {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} 不是偶数", self.0)
    }
}

impl std::error::Error for NotEven {}

impl TryFrom<i32> for EvenNumber {
    type Error = NotEven;

    fn try_from(value: i32) -> Result<Self, Self::Error> {
        if value % 2 == 0 {
            Ok(EvenNumber(value))
        } else {
            Err(NotEven(value))
        }
    }
}

impl From<EvenNumber> for i32 {
    fn from(value: EvenNumber) -> Self {
        value.0
    }
}

impl FromStr for EvenNumber {
    type Err = NotEven;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let value: i32 = s.trim().parse().map_err(|_| NotEven(i32::MIN))?;
        EvenNumber::try_from(value)
    }
}

impl fmt::Display for EvenNumber {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Even({})", self.0)
    }
}

/// 演示 `Deref`：`Shell` 透明地转发 `String` 的方法。
#[derive(Debug, Clone)]
pub struct Shell(pub String);

impl Deref for Shell {
    type Target = String;

    fn deref(&self) -> &String {
        &self.0
    }
}

impl Shell {
    /// 固有方法：名字与 `String` 的方法不同，点是运算符会先找它。
    pub fn shout(&self) -> String {
        self.0.to_uppercase()
    }
}

/// `as` 转换结果汇总。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CastSummary {
    /// `300u16 as u8`：截断低 8 位。
    pub truncate: u8,
    /// `-1i8 as u8`：补码重解释。
    pub sign_reinterpret: u8,
    /// `3.9f64 as i32`：向零截断。
    pub float_trunc: i32,
    /// `1e20f64 as i32`：饱和到最大值（不是 UB，也不是回绕）。
    pub float_saturate: i32,
    /// `f64::NAN as i32`：NaN 转 0。
    pub float_nan: i32,
    /// `'中' as u32`：Unicode 标量值。
    pub char_code: u32,
    /// `65u8 as char`：仅 0..=255 可转，65 -> 'A'。
    pub byte_char: char,
}

/// 执行所有 `as` 示例。
// 故意演示 `f64::NAN as i32`（Rust 的浮点转整数是饱和转换，NaN 得 0）；
// 实际业务里应先 `is_nan()` 判断，而不是依赖饱和结果。
#[allow(clippy::cast_nan_to_int)]
pub fn cast_summary() -> CastSummary {
    CastSummary {
        truncate: 300u16 as u8,
        sign_reinterpret: -1i8 as u8,
        float_trunc: 3.9f64 as i32,
        float_saturate: 1e20f64 as i32,
        float_nan: f64::NAN as i32,
        char_code: '中' as u32,
        byte_char: 65u8 as char,
    }
}

/// 两个 `transmute` 示例：大小相同且目标类型任意位模式都合法，因此安全。
// 这里故意保留 transmute 以展示它的写法；编译器会提示可用 to_bits / to_ne_bytes 替代。
// 真实项目应优先选用后者：更短、无需 unsafe，也更能表达“按位解释”的意图。
#[allow(unnecessary_transmutes)]
pub fn transmute_demo() -> (u32, [u8; 4]) {
    // SAFETY: f32 与 u32 都是 4 字节、无填充，且 u32 的任意位模式都合法。
    // 更推荐：1.0f32.to_bits()。
    let bits: u32 = unsafe { std::mem::transmute::<f32, u32>(1.0) };
    // SAFETY: u32 与 [u8; 4] 都是 4 字节、对齐 4 / 1，字节数组任意位模式都合法。
    // 更推荐：0x1122_3344u32.to_ne_bytes()（显式表达本机字节序）。
    let bytes: [u8; 4] = unsafe { std::mem::transmute::<u32, [u8; 4]>(0x1122_3344) };
    (bits, bytes)
}

/// `AsRef<str>`：接受 `&str`、`String` 等各种可当作字符串借用的类型。
pub fn double_chars<S: AsRef<str>>(input: S) -> String {
    let text = input.as_ref();
    let mut out = String::new();
    for ch in text.chars() {
        out.push(ch);
        out.push(ch);
    }
    out
}

/// 演示。
pub fn demo() {
    let c = Celsius(25.0);
    let f: Fahrenheit = c.into();
    println!("[n04] {c:?} -> {f:?} -> {:?}", to_fahrenheit(c));
    println!("[n04] 212°F -> {:?}", Celsius::from(Fahrenheit(212.0)));

    println!(
        "[n04] EvenNumber::try_from(4) = {:?}",
        EvenNumber::try_from(4)
    );
    println!(
        "[n04] EvenNumber::try_from(5) = {:?}",
        EvenNumber::try_from(5).map_err(|e| e.to_string())
    );
    println!(
        "[n04] \"8\".parse::<EvenNumber>() = {:?}",
        "8".parse::<EvenNumber>().map(|n| n.to_string())
    );
    let even: i32 = EvenNumber(10).into();
    println!("[n04] EvenNumber -> i32 = {even}");

    let shell = Shell(String::from("hello, rust"));
    println!(
        "[n04] Shell.len() 通过 Deref = {}，shout = {}",
        shell.len(),
        shell.shout()
    );

    println!("[n04] cast_summary = {:?}", cast_summary());
    let (bits, bytes) = transmute_demo();
    println!("[n04] transmute 1.0f32 bits = {bits:#x}，0x11223344 bytes = {bytes:?}");
    println!("[n04] double_chars(\"Rust\") = {}", double_chars("Rust"));
    println!(
        "[n04] double_chars(String) = {}",
        double_chars(String::from("ab"))
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn from_into_temperature_roundtrip() {
        let c = Celsius(100.0);
        let f: Fahrenheit = c.into();
        assert!((f.0 - 212.0).abs() < 1e-9);
        assert_eq!(to_fahrenheit(c), f);
        let back: Celsius = f.into();
        assert!((back.0 - 100.0).abs() < 1e-9);
        let frozen = to_fahrenheit(Celsius(0.0));
        assert_eq!(frozen, Fahrenheit(32.0));
    }

    #[test]
    fn try_from_validates_and_from_is_lossless() {
        assert_eq!(EvenNumber::try_from(0), Ok(EvenNumber(0)));
        assert_eq!(EvenNumber::try_from(-4), Ok(EvenNumber(-4)));
        assert_eq!(EvenNumber::try_from(3), Err(NotEven(3)));
        assert_eq!(i32::from(EvenNumber(-8)), -8);

        assert_eq!("42".parse::<EvenNumber>(), Ok(EvenNumber(42)));
        assert_eq!("43".parse::<EvenNumber>(), Err(NotEven(43)));
        assert!(matches!(
            "abc".parse::<EvenNumber>(),
            Err(NotEven(i32::MIN))
        ));
    }

    #[test]
    fn deref_forwards_methods_without_inheritance() {
        let shell = Shell(String::from("Hello"));
        assert_eq!(shell.len(), 5);
        assert!(shell.starts_with("He"));
        assert_eq!(shell.shout(), "HELLO");
        // &Shell 通过 deref coercion 变成 &str
        fn takes_str(text: &str) -> usize {
            text.len()
        }
        assert_eq!(takes_str(&shell), 5);
    }

    #[test]
    fn as_casts_follow_defined_rules() {
        let casts = cast_summary();
        assert_eq!(casts.truncate, 44);
        assert_eq!(casts.sign_reinterpret, 255);
        assert_eq!(casts.float_trunc, 3);
        assert_eq!(casts.float_saturate, i32::MAX);
        assert_eq!(casts.float_nan, 0);
        assert_eq!(casts.char_code, 0x4E2D);
        assert_eq!(casts.byte_char, 'A');

        // 浮点负溢出饱和到 MIN；向零截断对负数也成立。
        assert_eq!(-3.9f64 as i32, -3);
        assert_eq!(-1e20f64 as i32, i32::MIN);
        assert_eq!(f64::INFINITY as i32, i32::MAX);
        assert_eq!(f64::NEG_INFINITY as i32, i32::MIN);
        assert_eq!(300u16 as u8, 44);
    }

    #[test]
    fn safe_alternatives_match_transmute() {
        let (bits, bytes) = transmute_demo();
        assert_eq!(bits, 1.0f32.to_bits());
        assert_eq!(f32::from_bits(bits), 1.0);
        assert_eq!(bytes, 0x1122_3344u32.to_ne_bytes());

        let value = 0x3F80_0000u32;
        assert_eq!(f32::from_bits(value), 1.0);
    }

    #[test]
    fn as_ref_accepts_multiple_string_types() {
        assert_eq!(double_chars("ab"), "aabb");
        assert_eq!(double_chars(String::from("Rust")), "RRuusstt");
        assert_eq!(double_chars("你好"), "你你好好");
    }
}
