//! `tour`：按章节运行 `rust-relearn` 里的演示代码。
//!
//! 用法见 `print_help()`，或直接运行：
//!
//! ```text
//! cargo run --bin tour -- help
//! cargo run --bin tour -- 04
//! cargo run --bin tour -- nomicon 01
//! cargo run --bin tour -- modern 02
//! ```

use std::process::ExitCode;

use rust_relearn::{modern, nomicon, trpl};

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("错误：{message}\n");
            print_help();
            ExitCode::from(2)
        }
    }
}

fn run(args: &[String]) -> Result<(), String> {
    let Some(first) = args.first() else {
        print_help();
        return Ok(());
    };

    let first = first.as_str();
    match first {
        "help" | "-h" | "--help" if args.len() == 1 => print_help(),
        "help" | "-h" | "--help" => return Err(format!("`{first}` 不接受额外参数")),
        "list" if args.len() == 1 => list_all(),
        "list" => return Err("`list` 不接受额外参数".to_string()),
        "all" if args.len() == 1 => {
            run_all_trpl();
            run_all_nomicon();
            run_all_modern();
        }
        "all" => return Err("`all` 不接受额外参数".to_string()),
        "trpl" => match args.get(1) {
            Some(key) if args.len() == 2 => run_trpl(key)?,
            Some(_) => return Err("`trpl` 最多接受一个章节编号，如 `trpl 04`".to_string()),
            None => run_all_trpl(),
        },
        "nomicon" => match args.get(1) {
            Some(key) if args.len() == 2 => run_nomicon(key)?,
            Some(_) => return Err("`nomicon` 最多接受一个编号，如 `nomicon 03`".to_string()),
            None => run_all_nomicon(),
        },
        "modern" => match args.get(1) {
            Some(key) if args.len() == 2 => run_modern(key)?,
            Some(_) => return Err("`modern` 最多接受一个编号，如 `modern 02`".to_string()),
            None => run_all_modern(),
        },
        chapter if args.len() == 1 => run_trpl(chapter)?,
        other => {
            return Err(format!(
                "无法识别参数 `{other}`（它可能是多余参数，或不是合法子命令）"
            ));
        }
    }
    Ok(())
}

fn run_trpl(key: &str) -> Result<(), String> {
    if trpl::run_chapter(key) {
        Ok(())
    } else {
        Err(format!(
            "未找到 TRPL 章节 `{key}`（可用编号：02–20，例如 `04` 或 `trpl 04`）"
        ))
    }
}

fn run_nomicon(key: &str) -> Result<(), String> {
    if nomicon::run_topic(key) {
        Ok(())
    } else {
        Err(format!(
            "未找到 Nomicon 专题 `{key}`（可用编号：01–09，例如 `nomicon 03`）"
        ))
    }
}

fn run_modern(key: &str) -> Result<(), String> {
    if modern::run_topic(key) {
        Ok(())
    } else {
        Err(format!(
            "未找到 Modern 专题 `{key}`（可用编号：01–04，例如 `modern 02`）"
        ))
    }
}

fn run_all_trpl() {
    for entry in trpl::CHAPTERS {
        let _ = trpl::run_chapter(entry.key);
    }
}

fn run_all_nomicon() {
    for topic in nomicon::TOPICS {
        let _ = nomicon::run_topic(topic.key);
    }
}

fn run_all_modern() {
    for topic in modern::TOPICS {
        let _ = modern::run_topic(topic.key);
    }
}

fn list_all() {
    println!("== TRPL 对照章节（cargo run --bin tour -- <编号>）==");
    for entry in trpl::CHAPTERS {
        println!("  {}  {}", entry.key, entry.title);
    }
    println!("\n== Rustonomicon 对照专题（cargo run --bin tour -- nomicon <编号>）==");
    for topic in nomicon::TOPICS {
        println!("  {}  {}", topic.key, topic.title);
    }
    println!("\n== 现代 Rust 专题（cargo run --bin tour -- modern <编号>）==");
    for topic in modern::TOPICS {
        println!("  {}  {}", topic.key, topic.title);
    }
}

fn print_help() {
    println!(
        "\
rust-relearn · 对照式 Rust 学习工程

用法：
  cargo run --bin tour -- help              显示本帮助
  cargo run --bin tour -- list              列出全部 TRPL / Nomicon / Modern 条目
  cargo run --bin tour -- all               依次运行 TRPL + Nomicon + Modern 全部演示
  cargo run --bin tour -- trpl              运行 TRPL 全部章节（02–20）
  cargo run --bin tour -- 04                运行 TRPL 第 04 章（等价于 `trpl 04`）
  cargo run --bin tour -- nomicon           运行 Nomicon 全部专题（01–09）
  cargo run --bin tour -- nomicon 03        运行 Nomicon 专题 03
  cargo run --bin tour -- modern            运行现代 Rust 全部专题（01–04）
  cargo run --bin tour -- modern 02         运行现代 Rust 专题 02

其他可执行程序：
  cargo run --bin minigrep -- --help        第 12 章 I/O 项目：迷你 grep
  cargo run --bin webserver -- 127.0.0.1:7878   第 20 章多线程 Web 服务器
  cargo run --example guessing_game          第 2 章猜数字（互动）

学习建议：先读对应模块顶部的 `//!` 文档，再运行演示，最后改代码并 `cargo test`。"
    );
}
