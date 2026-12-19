//! `minigrep` 命令行入口：只负责参数、环境变量、stdout 与退出码。
//!
//! 真正的搜索逻辑在库模块 `rust_relearn::minigrep` 里，方便单元测试和集成测试。

use std::io;
use std::process::ExitCode;

use rust_relearn::minigrep::{USAGE, apply_env, parse_args, run};

fn main() -> ExitCode {
    let raw_args: Vec<String> = std::env::args().skip(1).collect();

    if raw_args.iter().any(|arg| arg == "-h" || arg == "--help") {
        print!("{USAGE}");
        return ExitCode::SUCCESS;
    }

    let config = match parse_args(std::iter::once(String::from("minigrep")).chain(raw_args)) {
        Ok(config) => apply_env(config),
        Err(error) => {
            eprintln!("参数错误：{error}");
            return ExitCode::from(2);
        }
    };

    let mut stdout = io::stdout().lock();
    match run(&config, &mut stdout) {
        Ok(_) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("运行错误：{error}");
            ExitCode::from(2)
        }
    }
}
