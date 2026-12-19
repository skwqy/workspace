//! # TRPL 第 20 章 · 最终项目：多线程 Web 服务器
//!
//! **对应阅读**：[最终项目：构建一个多线程 Web 服务器](https://kaisery.github.io/trpl-zh-cn/ch20-00-final-project-a-web-server.html)
//!
//! ## 先带走这三件事
//!
//! 1. 一个 HTTP 响应 = 状态行 + 头部（含 `Content-Length`）+ 空行 + 正文；HTTP/1.1 用 `\r\n` 换行。
//! 2. 朴素多线程服务器可以每个连接 `thread::spawn`，但高并发下线程数会爆炸；[`ThreadPool`] 固定工作线程数，
//!    通过 `mpsc` 派发 `Box<dyn FnOnce() + Send + 'static>` 任务。
//! 3. **锁只保护 `receiver.recv()`，拿到任务后就释放锁**，否则所有 worker 会串行执行。
//!    线程池 `Drop` 时先丢弃 `Sender` 让 worker 的 `recv()` 返回 `Err` 退出，再逐个 `join`。
//!
//! ## 代码地图
//!
//! - [`Route`] / [`route_for`]：解析请求行里的路径（`/`、`/sleep`、其他）。
//! - [`response_for_request_line`]：纯函数生成响应，便于单元测试。
//! - [`handle_connection`]：读取请求行与头部，写回响应（`/sleep` 延迟 3 秒，用于观察多线程效果）。
//! - [`ThreadPool`]：固定大小线程池、任务队列、优雅关闭。
//! - [`run`]：绑定地址并循环 accept；[`DEFAULT_ADDR`] 为默认监听地址。
//!
//! ## 运行
//!
//! ```text
//! cargo run --bin webserver -- 7878
//! # 浏览器打开 http://127.0.0.1:7878/  或  http://127.0.0.1:7878/sleep
//! cargo run --bin tour -- 20
//! ```
//!
//! 这是教学服务器：没有 Keep-Alive、TLS、路由框架、请求体解析与超时设置；
//! 生产请用 tokio / axum / hyper 等成熟生态。
//!
//! ## 常见坑
//!
//! - 不在 worker 循环里长期持锁；用一个小块拿到 `job` 后立刻释放 guard。
//! - HTTP 头与正文之间必须有**一个空行**（`\r\n\r\n`）；响应正文用字节长度而不是字符数（`Content-Length`）。
//! - 线程 panic 会让 `join` 返回 `Err`；教学版忽略该错误，生产需要记录并决定是否重建 worker。

use std::io::{self, BufRead, BufReader, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;
use std::time::Duration;

/// 默认监听地址（只绑定本机回环）。
pub const DEFAULT_ADDR: &str = "127.0.0.1:7878";

/// 路由：只支持两个路径，用于演示。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Route {
    /// `/`：首页。
    Root,
    /// `/sleep`：延迟 3 秒后返回（演示线程池并发）。
    Sleep,
    /// 其他路径或非法请求：404。
    NotFound,
}

/// 从请求行（如 `GET /sleep HTTP/1.1`）解析路由。
///
/// 只支持 `GET` 和 `HEAD`（教学简化），不解析查询串。
pub fn route_for(request_line: &str) -> Route {
    let mut parts = request_line.split_whitespace();
    let Some(method) = parts.next() else {
        return Route::NotFound;
    };
    let Some(path) = parts.next() else {
        return Route::NotFound;
    };
    if !matches!(method, "GET" | "HEAD") {
        return Route::NotFound;
    }
    // 去掉可能的查询串：`/?q=...` 仍然视为根路径。
    let path = path.split('?').next().unwrap_or(path);
    match path {
        "/" => Route::Root,
        "/sleep" => Route::Sleep,
        _ => Route::NotFound,
    }
}

/// 给定路由返回（状态行, 响应正文）。
pub fn status_and_body(route: Route) -> (&'static str, &'static str) {
    match route {
        Route::Root => (
            "HTTP/1.1 200 OK",
            "<!DOCTYPE html><html lang=\"zh-CN\"><head><meta charset=\"utf-8\"><title>Rust 复习</title></head>\
             <body><h1>你好，Rust Web 服务！</h1><p>试试 <a href=\"/sleep\">/sleep</a> 观察并发。</p></body></html>",
        ),
        Route::Sleep => ("HTTP/1.1 200 OK", "slept 3 seconds"),
        Route::NotFound => ("HTTP/1.1 404 NOT FOUND", "<h1>404 Not Found</h1>"),
    }
}

/// 把状态行和正文拼成完整 HTTP/1.1 响应（UTF-8 字节长度写入 `Content-Length`）。
pub fn render_response(status_line: &str, body: &str) -> String {
    format!(
        "{status_line}\r\nContent-Length: {}\r\nContent-Type: text/html; charset=utf-8\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

/// 纯函数：请求行 -> 完整 HTTP 响应（不 sleep，方便测试）。
pub fn response_for_request_line(request_line: &str) -> String {
    let (status, body) = status_and_body(route_for(request_line));
    render_response(status, body)
}

/// 处理一个 TCP 连接：读请求行与全部头部，写回响应。
///
/// `/sleep` 会睡眠 3 秒——用两个浏览器标签分别访问 `/` 与 `/sleep` 可以看到线程池至少有 2 个 worker 时
/// 首页不会被睡眠请求阻塞。
pub fn handle_connection(mut stream: TcpStream) -> io::Result<()> {
    let request_line = {
        let mut reader = BufReader::new(&stream);
        let mut line = String::new();
        if reader.read_line(&mut line)? == 0 {
            return Ok(()); // 客户端什么都没发就关闭了
        }
        // 读完头部，直到空行为止；教学版不保存头部。
        loop {
            let mut header = String::new();
            let read = reader.read_line(&mut header)?;
            if read == 0 || header == "\r\n" || header == "\n" {
                break;
            }
        }
        line
    };

    let route = route_for(request_line.trim_end_matches(['\r', '\n']));
    if route == Route::Sleep {
        thread::sleep(Duration::from_secs(3));
    }
    // HEAD 只返回头部：教学简化，这里直接写空正文。
    let (status, body) = if request_line.starts_with("HEAD ") {
        let (status, _) = status_and_body(route);
        (status, "")
    } else {
        status_and_body(route)
    };
    let response = render_response(status, body);
    stream.write_all(response.as_bytes())?;
    stream.flush()
}

/// 线程池中的任务类型：取得所有权、可跨线程、只执行一次。
type Job = Box<dyn FnOnce() + Send + 'static>;

/// 固定数量工作线程 + 无界 `mpsc` 队列。
///
/// 这是 TRPL 第 20 章的实现；生产线程池会使用有界队列、超时、背压和更容易观测的 shutdown 信号。
pub struct ThreadPool {
    workers: Vec<Worker>,
    sender: Option<mpsc::Sender<Job>>,
}

impl ThreadPool {
    /// 创建 `size` 个工作线程的线程池。
    ///
    /// # Panics
    ///
    /// `size == 0` 时 panic。
    pub fn new(size: usize) -> Self {
        assert!(size > 0, "线程池大小必须大于 0");
        let (sender, receiver) = mpsc::channel::<Job>();
        let receiver = Arc::new(Mutex::new(receiver));
        let mut workers = Vec::with_capacity(size);
        for id in 0..size {
            workers.push(Worker::new(id, Arc::clone(&receiver)));
        }
        Self {
            workers,
            sender: Some(sender),
        }
    }

    /// 工作线程数量。
    pub fn size(&self) -> usize {
        self.workers.len()
    }

    /// 提交一个任务；如果线程池已经关闭，静默忽略（教学简化）。
    pub fn execute<F>(&self, task: F)
    where
        F: FnOnce() + Send + 'static,
    {
        if let Some(sender) = &self.sender {
            let _ = sender.send(Box::new(task));
        }
    }
}

impl Drop for ThreadPool {
    fn drop(&mut self) {
        // 先丢弃 sender：所有 worker 的 recv() 会返回 Err，从而退出循环。
        drop(self.sender.take());
        for worker in &mut self.workers {
            if let Some(handle) = worker.thread.take() {
                let _ = handle.join();
            }
        }
    }
}

struct Worker {
    thread: Option<thread::JoinHandle<()>>,
}

impl Worker {
    fn new(id: usize, receiver: Arc<Mutex<mpsc::Receiver<Job>>>) -> Self {
        let builder = thread::Builder::new().name(format!("worker-{id}"));
        let thread = builder
            .spawn(move || {
                loop {
                    // 注意 guard 的作用域：拿到 job 之后锁就释放了，
                    // 不能让 MutexGuard 跨越 job() 的执行，否则线程池退化成串行。
                    let job = {
                        let guard = match receiver.lock() {
                            Ok(guard) => guard,
                            Err(poisoned) => poisoned.into_inner(), // 某 worker 持锁 panic 时仍继续
                        };
                        guard.recv()
                    };
                    match job {
                        Ok(job) => job(),
                        Err(_) => break, // sender 全部丢弃，线程池关闭
                    }
                }
            })
            .expect("创建工作线程失败");
        Self {
            thread: Some(thread),
        }
    }
}

/// 启动多线程 HTTP 服务器（阻塞运行）。
pub fn run(addr: &str, pool_size: usize) -> io::Result<()> {
    let listener = TcpListener::bind(addr)?;
    let pool = ThreadPool::new(pool_size);
    for stream in listener.incoming() {
        let stream = stream?;
        pool.execute(move || {
            let _ = handle_connection(stream);
        });
    }
    Ok(())
}

/// 演示：不真正监听端口，只展示路由、响应与线程池任务执行。
pub fn demo() {
    for line in [
        "GET / HTTP/1.1",
        "GET /sleep HTTP/1.1",
        "GET /nope HTTP/1.1",
        "POST / HTTP/1.1",
    ] {
        let route = route_for(line);
        let (status, _) = status_and_body(route);
        println!("[web] {line:?} -> {route:?} -> {status}");
    }
    let response = response_for_request_line("GET / HTTP/1.1");
    let first_line = response.lines().next().unwrap_or("");
    println!(
        "[web] 首页响应状态：{first_line}，总字节数 {}",
        response.len()
    );

    let pool = ThreadPool::new(2);
    println!("[web] ThreadPool::new(2).size() = {}", pool.size());
    let (tx, rx) = mpsc::channel();
    for task_id in 0..4 {
        let tx = tx.clone();
        pool.execute(move || {
            tx.send(task_id * 10).expect("演示通道仍打开");
        });
    }
    drop(tx);
    let mut results: Vec<i32> = rx.iter().collect();
    results.sort_unstable();
    println!("[web] 线程池任务结果 = {results:?}");
    drop(pool);
    println!("[web] 线程池已优雅关闭（Drop 时 join 所有 worker）");
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn route_parsing() {
        assert_eq!(route_for("GET / HTTP/1.1"), Route::Root);
        assert_eq!(route_for("GET /?x=1 HTTP/1.1"), Route::Root);
        assert_eq!(route_for("GET /sleep HTTP/1.1"), Route::Sleep);
        assert_eq!(route_for("GET /missing HTTP/1.1"), Route::NotFound);
        assert_eq!(route_for("POST / HTTP/1.1"), Route::NotFound);
        assert_eq!(route_for(""), Route::NotFound);
        assert_eq!(route_for("GET"), Route::NotFound);
    }

    #[test]
    fn response_has_headers_and_byte_content_length() {
        let response = response_for_request_line("GET / HTTP/1.1");
        assert!(response.starts_with("HTTP/1.1 200 OK\r\n"));
        assert!(response.contains("Content-Length: "));
        assert!(response.contains("\r\n\r\n"));
        let body = response.split_once("\r\n\r\n").unwrap().1;
        assert!(body.contains("你好，Rust Web 服务"));
        assert!(response.contains(&format!("Content-Length: {}", body.len())));

        let missing = response_for_request_line("GET /missing HTTP/1.1");
        assert!(missing.starts_with("HTTP/1.1 404 NOT FOUND\r\n"));
    }

    #[test]
    fn thread_pool_executes_all_tasks_and_shuts_down() {
        let completed = Arc::new(AtomicUsize::new(0));
        let pool = ThreadPool::new(3);
        assert_eq!(pool.size(), 3);
        let (tx, rx) = mpsc::channel();
        for _ in 0..10 {
            let tx = tx.clone();
            let completed = Arc::clone(&completed);
            pool.execute(move || {
                completed.fetch_add(1, Ordering::SeqCst);
                tx.send(()).expect("测试通道仍打开");
            });
        }
        drop(tx);
        for _ in 0..10 {
            rx.recv_timeout(Duration::from_secs(3))
                .expect("任务应在超时前完成");
        }
        assert_eq!(completed.load(Ordering::SeqCst), 10);
        drop(pool); // 所有 sender 已 drop，worker 的 recv 返回 Err，join 正常结束
    }

    #[test]
    #[should_panic(expected = "线程池大小必须大于 0")]
    fn zero_sized_pool_panics() {
        let _ = ThreadPool::new(0);
    }

    #[test]
    fn live_connection_returns_root_page() {
        let listener = TcpListener::bind("127.0.0.1:0").expect("绑定临时端口");
        let addr = listener.local_addr().expect("取得本地地址");
        let server = thread::spawn(move || {
            let (stream, _) = listener.accept().expect("接受连接");
            handle_connection(stream).expect("处理连接");
        });

        let mut client = TcpStream::connect(addr).expect("连接服务器");
        client
            .write_all(b"GET / HTTP/1.1\r\nHost: localhost\r\nConnection: close\r\n\r\n")
            .expect("发送请求");
        let mut response = String::new();
        io::Read::read_to_string(&mut client, &mut response).expect("读取响应");
        server.join().expect("服务器线程不应 panic");
        assert!(response.starts_with("HTTP/1.1 200 OK\r\n"));
        assert!(response.contains("你好，Rust Web 服务"));
    }
}
