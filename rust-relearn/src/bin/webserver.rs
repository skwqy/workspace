//! `webserver` 入口：`cargo run --bin webserver -- [端口或 addr:port]`。
//!
//! 默认监听 `127.0.0.1:7878`。按 Ctrl+C 停止。

use std::process::ExitCode;

use rust_relearn::web_server::{DEFAULT_ADDR, run};

fn main() -> ExitCode {
    let arg = std::env::args().nth(1);
    let addr = match arg {
        Some(value) if value == "-h" || value == "--help" => {
            println!("用法: webserver [端口 | host:port]（默认 {DEFAULT_ADDR}）");
            println!("示例: webserver 8080  或  webserver 127.0.0.1:8080");
            return ExitCode::SUCCESS;
        }
        Some(value) if value.contains(':') => value,
        Some(value) => format!("127.0.0.1:{value}"),
        None => String::from(DEFAULT_ADDR),
    };

    println!("[webserver] 监听 http://{addr}（Ctrl+C 停止）");
    println!("[webserver] 试试 http://{addr}/ 和 http://{addr}/sleep");
    match run(&addr, 4) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("[webserver] 启动失败：{error}");
            ExitCode::from(1)
        }
    }
}
