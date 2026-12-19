//! # TRPL 第 12 章 · I/O 项目：`minigrep`
//!
//! **对应阅读**：[一个 I/O 项目：构建命令行程序](https://kaisery.github.io/trpl-zh-cn/ch12-00-an-io-project.html)
//!
//! 这是本工程的第一个“完整小工具”，把前面学的所有权、`Result`、生命周期、迭代器、测试串起来：
//! - 命令行参数解析（[`parse_args`] / [`Config`]），错误用自定义 [`ConfigError`]；
//! - 文件搜索（[`search`]、[`search_case_insensitive`]），返回值借用文件内容（生命周期 `'a`）；
//! - 可测试的输出函数 [`run_with`]（注入任意 `Write`，测试里写进 `Vec<u8>`）；
//! - 二进制入口 `src/bin/minigrep.rs` 只负责参数、环境变量与退出码。
//!
//! ## 运行
//!
//! ```text
//! cargo run --bin minigrep -- "模式" 路径 [--ignore-case]
//! cargo run --bin minigrep -- --help
//! cargo run --bin tour -- 12
//! ```
//!
//! 支持 `-i` / `--ignore-case` 开关，以及原书的环境变量 `IGNORE_CASE`（非空即忽略大小写）。
//! 搜索使用的样例文本内置在 [`demo`] 中，不依赖额外文件。
//!
//! ## 常见坑
//!
//! - **不要在库函数里直接 `std::process::exit` 或打印到 stdout**：返回 `Result` / 写入注入的 `Write`，
//!   二进制入口决定退出码；这样库才可测试、可复用。
//! - `search` 返回 `Vec<&'a str>`，它的生命周期来自 `contents`，不是 `query`；所以 `query` 可以随便短命。
//! - 大小写不敏感搜索每次对 query 只 lower 一次，而不是每行重新 lower query。
//! - `env::var` 在 2024 仍然安全；但 `env::set_var` 在 2024 变成 `unsafe fn`（多线程环境改环境变量有数据竞争）。

use std::env;
use std::error::Error;
use std::fmt;
use std::fs;
use std::io::{self, Write};

/// 命令行用法说明（二进制 `--help` 与文档共用）。
pub const USAGE: &str = "\
用法: minigrep <模式> <文件> [选项]

选项:
  -i, --ignore-case   忽略大小写
  -h, --help          显示本帮助

环境变量:
  IGNORE_CASE         非空时等同 --ignore-case
";

/// 搜索配置。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Config {
    /// 要搜索的模式。
    pub query: String,
    /// 要搜索的文件路径。
    pub file_path: String,
    /// 是否忽略大小写。
    pub ignore_case: bool,
}

/// 参数解析错误。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigError {
    /// 缺少模式。
    MissingQuery,
    /// 缺少文件路径。
    MissingPath,
    /// 未知选项。
    UnknownFlag(String),
    /// 多余的位置参数。
    UnexpectedArgument(String),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigError::MissingQuery => write!(f, "缺少搜索模式\n{USAGE}"),
            ConfigError::MissingPath => write!(f, "缺少搜索文件路径\n{USAGE}"),
            ConfigError::UnknownFlag(flag) => write!(f, "未知选项 `{flag}`\n{USAGE}"),
            ConfigError::UnexpectedArgument(arg) => {
                write!(f, "多余的参数 `{arg}`\n{USAGE}")
            }
        }
    }
}

impl Error for ConfigError {}

/// 解析包括程序名在内的完整参数序列（`args[0]` 会被跳过）。
///
/// 支持选项出现在位置参数之前、之后或中间；`--` 之后全部按位置参数处理。
pub fn parse_args<I>(args: I) -> Result<Config, ConfigError>
where
    I: IntoIterator<Item = String>,
{
    let mut iter = args.into_iter();
    let _program = iter.next(); // 跳过 argv[0]

    let mut positionals: Vec<String> = Vec::new();
    let mut ignore_case = false;
    let mut only_positionals = false;
    for arg in iter {
        if only_positionals {
            positionals.push(arg);
            continue;
        }
        match arg.as_str() {
            "--" => only_positionals = true,
            "-i" | "--ignore-case" => ignore_case = true,
            flag if flag.starts_with('-') && flag != "-" => {
                return Err(ConfigError::UnknownFlag(flag.to_owned()));
            }
            _ => positionals.push(arg),
        }
    }

    let mut positionals = positionals.into_iter();
    let query = positionals.next().ok_or(ConfigError::MissingQuery)?;
    let file_path = positionals.next().ok_or(ConfigError::MissingPath)?;
    if let Some(extra) = positionals.next() {
        return Err(ConfigError::UnexpectedArgument(extra));
    }
    Ok(Config {
        query,
        file_path,
        ignore_case,
    })
}

/// 在 `contents` 中逐行查找子串 `query`（区分大小写）。
///
/// 返回的每一行都是 `contents` 的**切片借用**，生命周期 `'a` 来自 `contents`。
pub fn search<'a>(query: &str, contents: &'a str) -> Vec<&'a str> {
    contents
        .lines()
        .filter(|line| line.contains(query))
        .collect()
}

/// 在 `contents` 中逐行查找子串 `query`（忽略大小写）。
pub fn search_case_insensitive<'a>(query: &str, contents: &'a str) -> Vec<&'a str> {
    let query_lower = query.to_lowercase();
    contents
        .lines()
        .filter(|line| line.to_lowercase().contains(&query_lower))
        .collect()
}

/// 根据配置选择搜索模式。
pub fn search_with_config<'a>(config: &Config, contents: &'a str) -> Vec<&'a str> {
    if config.ignore_case {
        search_case_insensitive(&config.query, contents)
    } else {
        search(&config.query, contents)
    }
}

/// 把匹配行写入任意 `Write`；空匹配则不写任何行。
pub fn run_with<W: Write>(config: &Config, contents: &str, out: &mut W) -> io::Result<usize> {
    let matches = search_with_config(config, contents);
    for line in &matches {
        writeln!(out, "{line}")?;
    }
    Ok(matches.len())
}

/// 读取文件并执行搜索：库的 I/O 入口。
pub fn run<W: Write>(config: &Config, out: &mut W) -> Result<usize, Box<dyn Error>> {
    let contents = fs::read_to_string(&config.file_path)?;
    let count = run_with(config, &contents, out)?;
    Ok(count)
}

/// 检查环境变量 `IGNORE_CASE`（非空即启用），返回更新后的配置。
pub fn apply_env(mut config: Config) -> Config {
    if env::var("IGNORE_CASE").is_ok_and(|value| !value.is_empty()) {
        config.ignore_case = true;
    }
    config
}

/// 第 12 章演示：内置样例文本，不读写真实文件。
pub fn demo() {
    let contents = "\
Rust:
safe, fast, productive.
Pick three.
Trust me.";

    let config = Config {
        query: String::from("Rust"),
        file_path: String::from("<demo>"),
        ignore_case: false,
    };
    let exact = search_with_config(&config, contents);
    println!("[minigrep] 区分大小写搜索 \"Rust\" -> {exact:?}");

    let insensitive = Config {
        query: String::from("rUsT"),
        ignore_case: true,
        ..config.clone()
    };
    let matched = search_with_config(&insensitive, contents);
    println!("[minigrep] 忽略大小写搜索 \"rUsT\" -> {matched:?}");

    let mut output = Vec::new();
    let count = run_with(&insensitive, contents, &mut output).expect("写入 Vec 不会失败");
    println!(
        "[minigrep] run_with 写出 {count} 行：\n{}",
        String::from_utf8_lossy(&output)
    );

    let parsed = parse_args(
        ["minigrep", "three", "poem.txt", "--ignore-case"]
            .into_iter()
            .map(String::from),
    );
    println!("[minigrep] parse_args 示例 -> {parsed:?}");
    let bad = parse_args(["minigrep", "three"].into_iter().map(String::from));
    println!("[minigrep] 缺少参数示例 -> {}", bad.unwrap_err());
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\
Rust:
safe, fast, productive.
Pick three.
Trust me.";

    fn args(items: &[&str]) -> Vec<String> {
        items.iter().map(|item| (*item).to_owned()).collect()
    }

    #[test]
    fn parse_args_accepts_flags_in_any_position() {
        let config = parse_args(args(&["minigrep", "-i", "three", "poem.txt"])).unwrap();
        assert_eq!(config.query, "three");
        assert_eq!(config.file_path, "poem.txt");
        assert!(config.ignore_case);

        let config = parse_args(args(&["minigrep", "three", "poem.txt", "--ignore-case"])).unwrap();
        assert!(config.ignore_case);

        let config = parse_args(args(&["minigrep", "--", "-i", "poem.txt"])).unwrap();
        assert_eq!(config.query, "-i");
        assert_eq!(config.file_path, "poem.txt");
        assert!(!config.ignore_case);
    }

    #[test]
    fn parse_args_reports_precise_errors() {
        assert_eq!(
            parse_args(args(&["minigrep"])),
            Err(ConfigError::MissingQuery)
        );
        assert_eq!(
            parse_args(args(&["minigrep", "q"])),
            Err(ConfigError::MissingPath)
        );
        assert_eq!(
            parse_args(args(&["minigrep", "q", "f", "--bogus"])),
            Err(ConfigError::UnknownFlag(String::from("--bogus")))
        );
        assert_eq!(
            parse_args(args(&["minigrep", "q", "f", "extra"])),
            Err(ConfigError::UnexpectedArgument(String::from("extra")))
        );
    }

    #[test]
    fn search_is_case_sensitive_and_returns_borrowed_lines() {
        assert_eq!(search("Rust", SAMPLE), vec!["Rust:"]);
        // 注意 "Trust me." 中间包含小写子串 "rust"（T-rust），所以大小写敏感搜索也会命中它。
        assert_eq!(search("rust", SAMPLE), vec!["Trust me."]);
        assert_eq!(search("RUST", SAMPLE), Vec::<&str>::new());
        assert_eq!(search("safe", SAMPLE), vec!["safe, fast, productive."]);
        assert_eq!(search("three", SAMPLE), vec!["Pick three."]);
    }

    #[test]
    fn case_insensitive_search_lowercases_query_once() {
        assert_eq!(
            search_case_insensitive("rUsT", SAMPLE),
            vec!["Rust:", "Trust me."]
        );
        assert_eq!(
            search_case_insensitive("THREE", SAMPLE),
            vec!["Pick three."]
        );
    }

    #[test]
    fn run_with_writes_each_match_and_returns_count() {
        let config = Config {
            query: String::from("rUsT"),
            file_path: String::from("ignored"),
            ignore_case: true,
        };
        let mut output = Vec::new();
        let count = run_with(&config, SAMPLE, &mut output).unwrap();
        assert_eq!(count, 2);
        assert_eq!(String::from_utf8(output).unwrap(), "Rust:\nTrust me.\n");

        let missing = Config {
            query: String::from("nope"),
            file_path: String::from("ignored"),
            ignore_case: false,
        };
        let mut output = Vec::new();
        assert_eq!(run_with(&missing, SAMPLE, &mut output).unwrap(), 0);
        assert!(output.is_empty());
    }

    #[test]
    fn config_error_display_mentions_usage() {
        let text = ConfigError::MissingQuery.to_string();
        assert!(text.contains("缺少搜索模式"));
        assert!(text.contains("用法: minigrep"));
    }

    #[test]
    fn run_reads_file_and_reports_io_error() {
        let config = Config {
            query: String::from("x"),
            file_path: String::from("definitely_missing_minigrep_file.txt"),
            ignore_case: false,
        };
        let mut output = Vec::new();
        let err = run(&config, &mut output).unwrap_err();
        assert!(err.downcast_ref::<io::Error>().is_some());
    }
}
