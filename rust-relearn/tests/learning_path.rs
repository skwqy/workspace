//! 集成测试：像普通使用者一样从 crate 外部调用公开 API。
//!
//! 和 `src/` 里的单元测试不同，这里不能访问私有项，专门验证：
//! - 三条学习线的目录表完整且编号连续；
//! - 公开的 `minigrep` 库 API 能端到端跑通（解析参数 → 搜索 → 渲染输出）；
//! - 公开的 `web_server` 路由/响应纯函数行为符合预期；
//! - `--features extra-section` 开关只改变对应状态，不影响默认行为。

use rust_relearn::minigrep::{
    Config, ConfigError, apply_env, parse_args, run_with, search, search_case_insensitive,
};
use rust_relearn::modern::m04_cargo_tooling;
use rust_relearn::web_server::{Route, render_response, response_for_request_line, route_for};
use rust_relearn::{modern, nomicon, trpl};

const SAMPLE: &str = "\
Rust:
safe, fast, productive.
Pick three.
Trust me.";

fn string_args(args: &[&str]) -> Vec<String> {
    args.iter().map(|arg| (*arg).to_owned()).collect()
}

#[test]
fn trpl_catalog_has_all_chapters_from_02_to_20() {
    let keys: Vec<&str> = trpl::CHAPTERS.iter().map(|entry| entry.key).collect();
    assert_eq!(
        keys.len(),
        19,
        "TRPL 第 2–20 章共 19 个演示条目（第 1 章是工程本身）"
    );
    for number in 2..=20 {
        let expected = format!("{number:02}");
        assert!(
            keys.contains(&expected.as_str()),
            "缺少 TRPL 章节 {expected}"
        );
    }
    assert!(trpl::CHAPTERS.iter().all(|entry| !entry.title.is_empty()));
}

#[test]
fn nomicon_and_modern_catalogs_are_numbered_contiguously() {
    let nomicon_keys: Vec<&str> = nomicon::TOPICS.iter().map(|topic| topic.key).collect();
    let expected_nomicon = ["01", "02", "03", "04", "05", "06", "07", "08", "09"];
    assert_eq!(nomicon_keys, expected_nomicon);

    let modern_keys: Vec<&str> = modern::TOPICS.iter().map(|topic| topic.key).collect();
    let expected_modern = ["01", "02", "03", "04"];
    assert_eq!(modern_keys, expected_modern);
    assert!(nomicon::TOPICS.iter().all(|topic| !topic.title.is_empty()));
    assert!(modern::TOPICS.iter().all(|topic| !topic.title.is_empty()));
}

#[test]
fn unknown_demo_keys_are_rejected_without_panicking() {
    // 第 1 章没有独立 demo（它对应 Cargo.toml / README / tour 自身）。
    assert!(!trpl::run_chapter("01"));
    assert!(!trpl::run_chapter("99"));
    assert!(!nomicon::run_topic("10"));
    assert!(!nomicon::run_topic("nope"));
    assert!(!modern::run_topic("05"));
    assert!(!modern::run_topic(""));
}

#[test]
fn minigrep_library_end_to_end() {
    let config =
        parse_args(string_args(&["minigrep", "rust", "poem.txt", "-i"])).expect("参数合法");
    assert_eq!(
        config,
        Config {
            query: String::from("rust"),
            file_path: String::from("poem.txt"),
            ignore_case: true,
        }
    );

    assert_eq!(
        parse_args(string_args(&["minigrep", "only-query"])),
        Err(ConfigError::MissingPath)
    );
    assert_eq!(
        parse_args(string_args(&["minigrep", "q", "f", "--unknown"])),
        Err(ConfigError::UnknownFlag(String::from("--unknown")))
    );

    assert_eq!(search("Rust", SAMPLE), vec!["Rust:"]);
    assert_eq!(
        search_case_insensitive("rUsT", SAMPLE),
        vec!["Rust:", "Trust me."]
    );

    let mut rendered = Vec::new();
    let count = run_with(&config, SAMPLE, &mut rendered).expect("写入 Vec 不会失败");
    assert_eq!(count, 2);
    assert_eq!(String::from_utf8(rendered).unwrap(), "Rust:\nTrust me.\n");
}

#[test]
fn minigrep_apply_env_only_turns_flag_on() {
    let config = Config {
        query: String::from("q"),
        file_path: String::from("f"),
        ignore_case: false,
    };
    // 不修改进程环境（2024 里 set_var 还是 unsafe），只验证显式打开时保持不变。
    let already_enabled = Config {
        ignore_case: true,
        ..config.clone()
    };
    assert!(apply_env(already_enabled).ignore_case);
    // 环境里没有设置 IGNORE_CASE（或为空）时，默认配置保持 false。
    if std::env::var("IGNORE_CASE").is_err() {
        assert!(!apply_env(config).ignore_case);
    }
}

#[test]
fn web_server_routing_and_response_rendering() {
    assert_eq!(route_for("GET / HTTP/1.1"), Route::Root);
    assert_eq!(route_for("GET /?q=rust HTTP/1.1"), Route::Root);
    assert_eq!(route_for("HEAD /sleep HTTP/1.1"), Route::Sleep);
    assert_eq!(route_for("POST / HTTP/1.1"), Route::NotFound);
    assert_eq!(route_for("GET /missing HTTP/1.1"), Route::NotFound);
    assert_eq!(route_for(""), Route::NotFound);

    let response = response_for_request_line("GET / HTTP/1.1");
    assert!(response.starts_with("HTTP/1.1 200 OK\r\n"));
    assert!(response.contains("Content-Type: text/html; charset=utf-8\r\n"));

    let body = "<h1>你好</h1>";
    let rendered = render_response("HTTP/1.1 200 OK", body);
    assert!(rendered.contains(&format!("Content-Length: {}\r\n", body.len())));
    // 中文按 UTF-8 字节数计算，而不是字符数。
    assert!(body.len() > body.chars().count());
}

#[test]
fn feature_flag_status_matches_compilation() {
    let enabled = m04_cargo_tooling::extra_section_enabled();
    assert_eq!(enabled, cfg!(feature = "extra-section"));
    if enabled {
        assert!(m04_cargo_tooling::extra_section_status().contains("附录"));
    } else {
        assert!(m04_cargo_tooling::extra_section_status().contains("未启用"));
    }
}
