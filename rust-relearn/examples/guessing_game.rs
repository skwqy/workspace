//! TRPL 第 2 章交互版：`cargo run --example guessing_game`。
//!
//! 读取标准输入；输入 `quit` / `q` 退出。秘密数字用工程内 [`SmallRng`] 生成，不依赖 `rand`。

use std::io::{self, Write};

use rust_relearn::trpl::ch02_guessing_game::{GuessOutcome, GuessingGame, SmallRng, parse_guess};

fn main() -> io::Result<()> {
    let max = 100;
    let mut rng = SmallRng::from_time();
    let mut game = GuessingGame::with_rng(max, &mut rng);
    println!("猜一个 1..={max} 的数字；输入 q 退出。");

    let stdin = io::stdin();
    loop {
        print!("请输入你的猜测> ");
        io::stdout().flush()?;
        let mut line = String::new();
        if stdin.read_line(&mut line)? == 0 {
            println!("\n输入结束，再见。");
            break;
        }
        let trimmed = line.trim();
        if trimmed.eq_ignore_ascii_case("q") || trimmed.eq_ignore_ascii_case("quit") {
            println!("已退出。");
            break;
        }
        match parse_guess(trimmed, max) {
            Err(message) => println!("{message}"),
            Ok(value) => match game.guess(value) {
                GuessOutcome::TooSmall => println!("太小了！"),
                GuessOutcome::TooLarge => println!("太大了！"),
                GuessOutcome::Correct { attempts } => {
                    println!("猜中了！一共猜了 {attempts} 次。");
                    break;
                }
                GuessOutcome::OutOfRange => println!("请输入 1..={max} 之间的数字。"),
            },
        }
    }
    Ok(())
}
