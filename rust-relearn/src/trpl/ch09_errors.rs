//! # TRPL 第 9 章 · 错误处理
//!
//! **对应阅读**：[错误处理](https://kaisery.github.io/trpl-zh-cn/ch09-00-error-handling.html)
//!
//! ## 先带走这三件事
//!
//! 1. **可恢复错误返回 `Result<T, E>`**，不可恢复（程序 bug / 不变量被破坏）才 `panic!`。
//!    用户输入错误、文件不存在、网络超时都不是 panic 的理由。
//! 2. `?` 做两件事：`Err(e)` 时提前 `return Err(From::from(e))`；`Ok(v)` 时解包为 `v`。
//!    所以不同错误类型能在同一个函数里用 `?`，靠的是 `From` 转换。
//! 3. **库暴露具体错误类型**（调用方可以 `match`），**应用边界**再补充上下文并决定重试/退出码/日志。
//!
//! ## 代码地图
//!
//! - [`PortError`]：手写错误枚举，实现 `Display` + `Error` + `From<ParseIntError>`。
//! - [`parse_port`]：用 `?` 传播解析错误，再校验业务范围。
//! - [`first_line`]：`Option` 与 `Result` 组合（文件可以读成功但为空）。
//! - [`run_like_main`]：用 `Box<dyn Error>` 统一不同错误，适合二进制 `main` 的边界。
//! - [`shout_last`]：在返回 `Option` 的函数里用 `?`。
//!
//! ## 关于 `unwrap` / `expect`
//!
//! - 原型、测试、示例里可以常写；**生产代码里可预期的失败**要显式处理。
//! - 如果逻辑上不可能失败，用 `expect("这里为什么不会失败")` 把不变量写出来，比 `unwrap()` 更易排查。
//! - 第三方库场景：库常用 `thiserror` 定义错误类型，应用常用 `anyhow` 加语境；本工程零依赖，手写等价最小实现。
//!
//! ## 运行
//!
//! `cargo run --bin tour -- 09`；测试：`cargo test trpl::ch09_errors`

use std::error::Error;
use std::fmt;
use std::fs;
use std::io;
use std::num::ParseIntError;

/// 端口解析错误：库把自己能预料到的错误逐一列出来。
#[derive(Debug, PartialEq, Eq)]
pub enum PortError {
    /// 输入为空。
    Empty,
    /// 不是整数。
    NotNumber(ParseIntError),
    /// 整数不在 `1..=65535`。
    OutOfRange(u32),
}

impl fmt::Display for PortError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PortError::Empty => write!(f, "端口不能为空"),
            PortError::NotNumber(err) => write!(f, "端口不是合法整数：{err}"),
            PortError::OutOfRange(value) => {
                write!(f, "端口 {value} 超出 1..=65535 范围")
            }
        }
    }
}

impl Error for PortError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            PortError::NotNumber(err) => Some(err),
            PortError::Empty | PortError::OutOfRange(_) => None,
        }
    }
}

impl From<ParseIntError> for PortError {
    fn from(value: ParseIntError) -> Self {
        PortError::NotNumber(value)
    }
}

/// 把字符串解析成 TCP 端口号（`1..=65535`）。
///
/// 这里演示两种 `?`：
/// - 第一处：`parse()` 的 `ParseIntError` 经 `From` 自动转成 `PortError`；
/// - 第二处：显式 `map_err` 把 `u32` 范围内的值再检查成业务约束。
pub fn parse_port(raw: &str) -> Result<u16, PortError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(PortError::Empty);
    }
    let value: u32 = trimmed.parse()?; // From<ParseIntError> for PortError
    if value == 0 || value > u32::from(u16::MAX) {
        return Err(PortError::OutOfRange(value));
    }
    Ok(value as u16)
}

/// 读取文件第一行；文件存在但为空时返回 `Ok(None)`。
///
/// 注意 `Result<Option<String>, io::Error>`：**两种不同的“没有”**——
/// 外层 `Err` 表示读失败；内层 `None` 表示读成功但内容为空。
pub fn first_line(path: &str) -> Result<Option<String>, io::Error> {
    let content = fs::read_to_string(path)?;
    Ok(content.lines().next().map(str::to_owned))
}

/// 在返回 `Option` 的函数里使用 `?`：空字符串或没有最后一个字符时返回 `None`。
pub fn shout_last(s: &str) -> Option<String> {
    let last = s.chars().next_back()?;
    Some(last.to_uppercase().collect())
}

/// 在返回 `Box<dyn Error>` 的边界函数里，`?` 可以把 `io::Error`、`ParseIntError`、
/// `&str` 经 `From` 转成 `Box<dyn Error>`。这是二进制 `main` 常用的聚合写法。
pub fn run_like_main(path: &str) -> Result<u32, Box<dyn Error>> {
    let content = fs::read_to_string(path)?;
    let first = content.lines().next().ok_or("文件是空的")?;
    let value: u32 = first.trim().parse()?;
    Ok(value)
}

/// 应用边界补充语境：保留底层错误链，同时告诉用户是哪项配置出错。
pub fn configure_port(raw: &str) -> Result<u16, String> {
    parse_port(raw).map_err(|err| {
        let mut message = String::from("配置项 `port` 无效：");
        message.push_str(&err.to_string());
        let mut source = err.source();
        while let Some(cause) = source {
            message.push_str(" <- ");
            message.push_str(&cause.to_string());
            source = cause.source();
        }
        message
    })
}

/// 演示错误处理。
pub fn demo() {
    for raw in ["8080", " 65535 ", "0", "70000", "abc", ""] {
        match parse_port(raw) {
            Ok(port) => println!("[ch09] parse_port({raw:?}) = Ok({port})"),
            Err(err) => println!("[ch09] parse_port({raw:?}) = Err({err})"),
        }
    }
    println!(
        "[ch09] configure_port(\"abc\") = {:?}",
        configure_port("abc")
    );
    println!("[ch09] shout_last(\"rust\") = {:?}", shout_last("rust"));
    println!("[ch09] shout_last(\"\") = {:?}", shout_last(""));
    match first_line("这个文件不存在.txt") {
        Ok(Some(line)) => println!("[ch09] 第一行：{line}"),
        Ok(None) => println!("[ch09] 文件为空"),
        Err(err) => println!("[ch09] 读文件失败（可恢复）：{err}"),
    }
    match run_like_main("也不存在.txt") {
        Ok(value) => println!("[ch09] run_like_main = {value}"),
        Err(err) => println!("[ch09] run_like_main 聚合错误：{err}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_port_accepts_valid_and_rejects_out_of_range() {
        assert_eq!(parse_port("8080"), Ok(8080));
        assert_eq!(parse_port(" 1 "), Ok(1));
        assert_eq!(parse_port("65535"), Ok(65535));
        assert!(matches!(parse_port("0"), Err(PortError::OutOfRange(0))));
        assert!(matches!(
            parse_port("65536"),
            Err(PortError::OutOfRange(65536))
        ));
        assert!(matches!(parse_port("-1"), Err(PortError::NotNumber(_))));
        assert!(matches!(parse_port("abc"), Err(PortError::NotNumber(_))));
        assert!(matches!(parse_port("  "), Err(PortError::Empty)));
    }

    #[test]
    fn custom_error_display_and_source_chain() {
        let err = parse_port("abc").unwrap_err();
        assert_eq!(
            err.to_string(),
            "端口不是合法整数：invalid digit found in string"
        );
        assert!(err.source().is_some());
        assert!(err.to_string().contains("合法整数"));

        let err = parse_port("70000").unwrap_err();
        assert_eq!(err.to_string(), "端口 70000 超出 1..=65535 范围");
        assert!(err.source().is_none());

        let message = configure_port("abc").unwrap_err();
        assert!(message.starts_with("配置项 `port` 无效："));
        assert!(message.contains("<-"));
    }

    #[test]
    fn option_question_mark() {
        assert_eq!(shout_last("rust"), Some(String::from("T")));
        assert_eq!(shout_last("你好"), Some(String::from("好")));
        assert_eq!(shout_last(""), None);
    }

    #[test]
    fn missing_file_is_an_io_error_not_a_panic() {
        let result = first_line("definitely_not_exists_9f3a7c.txt");
        assert!(result.is_err());
        let err = result.unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::NotFound);
    }

    #[test]
    fn boxed_error_accepts_multiple_error_types() {
        let err = run_like_main("definitely_not_exists_9f3a7c.txt").unwrap_err();
        // Box<dyn Error> 可以向下转型回具体错误类型。
        let io_err = err
            .downcast_ref::<io::Error>()
            .expect("应能还原为 io::Error");
        assert_eq!(io_err.kind(), io::ErrorKind::NotFound);
    }
}
