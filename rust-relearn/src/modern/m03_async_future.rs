//! # Modern 03 · async / Future 原理与手写执行器
//!
//! 对应阅读：
//! - Asynchronous Programming in Rust（Async Book）：<https://rust-lang.github.io/async-book/>
//! - `std::future::Future` 文档：<https://doc.rust-lang.org/std/future/trait.Future.html>
//! - `std::pin` 文档：<https://doc.rust-lang.org/std/pin/index.html>
//!
//! TRPL 没有 async 章节，而很多同学第一次用 `async/.await` 是从 tokio 开始的：
//! 会写 `tokio::spawn`，却说不清 `.await` 到底在等什么。本模块**不引入任何第三方依赖**，
//! 用几百行 std 代码把下面这条链路走通：
//!
//! ```text
//! async fn / async {}  --编译器脱糖-->  实现 Future 的状态机
//!        │
//!        ├── poll(Pin<&mut Self>, &mut Context) -> Poll<Output>
//!        │         Pending 时注册 waker，Ready 时给出结果
//!        └── 被 executor 反复 poll，waker 负责“睡着的线程何时被叫醒”
//! ```
//!
//! ## 先带走这三件事
//!
//! 1. **`Future` 是惰性的状态机**：`async fn f()` 只是构造一个值，什么都不会执行；
//!    只有被 `poll` 才会推进，`Poll::Pending` 表示“先停在这里，waker 会再叫我”。
//! 2. **`Pin` 解决“自引用”**：async 状态机里可能保存指向自身局部变量的引用，
//!    一旦开始 poll 就不能再被 move；所以 `async` 生成的 Future 是 `!Unpin`，
//!    需要 `Box::pin` / `std::pin::pin!` 把它固定在原地。
//! 3. **标准库只有轮子零件，没有整车**：`Future`/`Waker`/`Context` 都在 std，
//!    但把 future 跑到完成需要 executor。tokio、smol、embassy 是不同的 executor 实现。
//!
//! ## 类型与概念速查
//!
//! | 名称 | 作用 | 在 std 里？ |
//! |------|------|-------------|
//! | `Future` | 可被轮询一次推进的状态机 | 是（`std::future::Future`） |
//! | `Poll<T>` | `Ready(T)` 完成 / `Pending` 未完成 | 是 |
//! | `Context` | `poll` 时传入，提供 `Waker` | 是 |
//! | `Waker` | 通知 executor “这个 future 又能推进了” | 是（1.85 起有 `Waker::noop()`） |
//! | `Pin<P>` | 保证被指对象在内存中不再移动 | 是 |
//! | `Unpin` | 标记“移动了也没事”的类型 | 是（auto trait） |
//! | executor | 反复 poll + 在 Pending 时睡眠并被 waker 唤醒 | **否**，第三方实现 |
//!
//! ## 代码地图
//!
//! - [`Countdown`]：手写 `impl Future`（最朴素的“每次 poll 前进一步”状态机）。
//! - [`YieldNow`]：先让出一次，下一次 poll 才返回完成。
//! - [`block_on`] / [`block_on_counting_wakes`]：最小执行器 + 自定义 `Wake` 计数器。
//! - [`Join2`]：把两个 `Future` 并发的组合子，演示 `Pin` 的结构固定（structural pinning）。
//! - [`add_then_double`]、[`async_closure_demo`]、[`AsyncCounter`]：`async fn`、async 闭包（1.85）、trait 中的 `async fn`。
//! - [`pin_stack_demo`]：`std::pin::pin!` 在栈上固定 future，再手动轮询。
//!
//! ## 常见坑
//!
//! - **在 async 里持有 `MutexGuard` 跨 `.await`**：大多数免费线程的锁守卫不是 `Send`，
//!   导致 future 不是 `Send`，`tokio::spawn` 直接拒绝；要缩小锁的作用域再 await。
//! - **`block_on` 里 `yield_now` 空转**：本模块的 [`block_on`] 用 `Waker::noop()`，
//!   只适合“每次 poll 都能前进”的教学 future；真实 executor 会在 `Pending` 时休眠线程，
//!   等 waker 被调用再唤醒。
//! - **`Pin::new(&mut fut)` 编译不过**：说明它是 `!Unpin`，用 `Box::pin` 或 `pin!`，
//!   不要用 `unsafe { Pin::new_unchecked(...) }` 绕过去——除非你能证明移动不会发生。
//! - **递归 async fn**：`async fn rec() { rec().await }` 类型无限大，需要
//!   `Box::pin(rec())` 断开循环（或者改成显式循环）。
//!
//! ## 运行
//!
//! ```text
//! cargo run --bin tour -- modern 03
//! cargo test modern::m03_async_future
//! ```

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::task::{Context, Poll, Wake, Waker};

// ===========================================================================
// 一、手写 Future：把“状态机”摊开给你看
// ===========================================================================

/// 一个倒计时 future：每被 poll 一次减一，减到 0 后下一次 poll 返回累计 poll 次数。
///
/// 编译器把 `async fn` 变成的正是类似这样的结构体：字段 = 局部变量快照，
/// `poll` 函数 = 从上次停下的状态继续执行。
#[derive(Debug)]
pub struct Countdown {
    remaining: u32,
    polls: u32,
}

impl Countdown {
    /// 从 `start` 开始倒计时。
    pub fn new(start: u32) -> Self {
        Self {
            remaining: start,
            polls: 0,
        }
    }

    /// 被 poll 过的总次数（演示用）。
    pub fn polls(&self) -> u32 {
        self.polls
    }
}

impl Future for Countdown {
    type Output = u32;

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<u32> {
        // Countdown 没有自引用，实现了 Unpin，所以这里可以安全地通过 DerefMut 访问字段。
        self.polls += 1;
        if self.remaining == 0 {
            Poll::Ready(self.polls)
        } else {
            self.remaining -= 1;
            // 告诉 executor：“我还没完，但可以马上再 poll 我一次。”
            // 真实 I/O future 会在注册好 epoll/IOCP 回调后再 wake，通常返回 Pending 后
            // 执行器线程就去睡了；这里为了演示主动 wake。
            cx.waker().wake_by_ref();
            Poll::Pending
        }
    }
}

/// 一个只让出一次执行权的 future：第一次 poll 返回 `Pending`，第二次才 `Ready(())`。
#[derive(Debug, Default)]
pub struct YieldNow {
    yielded: bool,
}

impl Future for YieldNow {
    type Output = ();

    fn poll(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<()> {
        if self.yielded {
            Poll::Ready(())
        } else {
            self.yielded = true;
            cx.waker().wake_by_ref();
            Poll::Pending
        }
    }
}

// ===========================================================================
// 二、最小执行器：block_on、Waker 与 Wake
// ===========================================================================

/// 最小单线程执行器：把 future 固定在栈上，反复 poll 直到 `Ready`。
///
/// - `std::pin::pin!`（1.68 稳定）在栈上固定 future，不产生堆分配；
/// - `Waker::noop()`（1.85 稳定）是一个什么都不做的 waker——对 [`Countdown`] 这种
///   “每次 poll 都能前进”的 future 足够；真实运行时要用自己的 waker 唤醒睡眠线程。
/// - `Pending` 时用 `thread::yield_now()` 让出时间片，避免纯忙等把单核占满。
///
/// 警告：这个函数只是教学用。如果 future 依赖外部事件（网络、定时器）并且只有事件发生时
/// 才通过 waker 唤醒，那么用 noop waker 会丢失唤醒信号，循环可能永远空转。
pub fn block_on<F: Future>(future: F) -> F::Output {
    let mut future = std::pin::pin!(future);
    let mut context = Context::from_waker(Waker::noop());
    loop {
        match future.as_mut().poll(&mut context) {
            Poll::Ready(output) => return output,
            Poll::Pending => std::thread::yield_now(),
        }
    }
}

/// 一个只统计“被唤醒多少次”的 waker 实现：演示 `std::task::Wake`。
#[derive(Debug, Default)]
pub struct CountingWake {
    wakes: AtomicUsize,
}

impl CountingWake {
    /// 读取目前累计的唤醒次数。
    pub fn wakes(&self) -> usize {
        self.wakes.load(Ordering::Relaxed)
    }
}

impl Wake for CountingWake {
    fn wake(self: Arc<Self>) {
        self.wake_by_ref();
    }

    fn wake_by_ref(self: &Arc<Self>) {
        self.wakes.fetch_add(1, Ordering::Relaxed);
    }
}

/// 带“唤醒计数”的 `block_on`：返回 `(输出, waker 被调用的次数)`。
///
/// 通过 `Waker::from(Arc<W>)` 把任意 `Wake + Send + Sync` 的类型变成 waker（1.51 起）。
/// 我们的 [`Countdown`] 每次 `Pending` 都调用 `wake_by_ref`，所以唤醒次数 = Pending 次数。
pub fn block_on_counting_wakes<F: Future>(future: F) -> (F::Output, usize) {
    let mut future = std::pin::pin!(future);
    let counter = Arc::new(CountingWake::default());
    let waker = Waker::from(Arc::clone(&counter));
    let mut context = Context::from_waker(&waker);
    loop {
        match future.as_mut().poll(&mut context) {
            Poll::Ready(output) => return (output, counter.wakes()),
            Poll::Pending => std::thread::yield_now(),
        }
    }
}

// ===========================================================================
// 三、async fn / async 块 / async 闭包 / trait 中的 async fn
// ===========================================================================

/// 普通 async 函数：调用它只构造 future，不执行函数体。
async fn double(value: i32) -> i32 {
    value * 2
}

/// 组合 async 函数与 async 块：`.await` 会挂起外层 future，直到内层 future 完成。
pub async fn add_then_double(a: i32, b: i32) -> i32 {
    let sum = async { a + b }.await;
    double(sum).await
}

/// 运行 [`add_then_double`]：`block_on(1 + 2 再乘 2)` = 6。
pub fn async_fn_demo() -> i32 {
    block_on(add_then_double(1, 2))
}

/// 1.85：async 闭包稳定（`async |args| { ... }` 与 `async move |args| { ... }`）。
///
/// 调用 async 闭包返回一个 future，闭包捕获规则与普通闭包一致；
/// 它实现了 `AsyncFn` / `AsyncFnMut` / `AsyncFnOnce`。
pub fn async_closure_demo() -> (i32, i32) {
    let add = async |a: i32, b: i32| a + b;
    let scale = async |value: i32| value * 10;
    let sum = block_on(add(1, 2));
    let scaled = block_on(scale(sum));
    (sum, scaled)
}

/// trait 中的 `async fn`（RPITIT，1.75 稳定）。
///
/// 这里在 trait 里显式写 `-> impl Future<Output = u32> + Send`，让调用方
/// 知道返回的 future 是 `Send`（可以跨线程 spawn）；实现处可以直接写 `async fn`。
pub trait AsyncCounter {
    /// 返回一个 future，最终得到不超过 `limit` 的计数值。
    fn count_to(&self, limit: u32) -> impl Future<Output = u32> + Send;
}

/// [`AsyncCounter`] 的实现：把自身步长与 `limit` 取小。
pub struct StepCounter(pub u32);

impl AsyncCounter for StepCounter {
    async fn count_to(&self, limit: u32) -> u32 {
        // 让出一次再返回，顺便证明 `.await` 真能挂起。
        YieldNow::default().await;
        self.0.min(limit)
    }
}

/// 演示 trait 中的 async fn：`StepCounter(5).count_to(100)` = 5。
pub fn async_trait_demo() -> u32 {
    let counter = StepCounter(5);
    block_on(counter.count_to(100))
}

/// 递归 async fn：直接递归会让 future 类型无限嵌套，必须 `Box::pin` 断开大小计算。
///
/// 这是 async 与普通递归最大的实践差异之一；报错通常是
/// “recursion in an `async fn` requires boxing”。
pub fn boxed_recursion(mut n: u32) -> Pin<Box<dyn Future<Output = u32> + Send>> {
    Box::pin(async move {
        let mut total = 0;
        while n > 0 {
            // 用循环替代递归，或像注释里那样 Box::pin 递归调用：
            // total += Box::pin(async { ... }).await;
            total += n;
            n -= 1;
            YieldNow::default().await;
        }
        total
    })
}

/// 运行 [`boxed_recursion`]：1 + 2 + 3 + 4 = 10。
pub fn boxed_recursion_demo() -> u32 {
    block_on(boxed_recursion(4))
}

// ===========================================================================
// 四、手写组合子 Join2：Pin 的结构固定（structural pinning）
// ===========================================================================

/// 同时轮询两个 future，都完成后按 `(A的输出, B的输出)` 返回。
///
/// 这是 `futures::join!` 的极简手写版，重点看 `Pin` 的用法：
/// - `first` / `second` 是**结构固定字段**：一旦整个 `Join2` 被 pin 住，
///   这两个字段在被 drop 之前绝不会被移动，所以可以 `Pin::new_unchecked` 投影；
/// - `first_output` / `second_output` **不是**结构固定字段：它们不参与 pin 投影，
///   可以随意 `Option::take()` 移动出来；
/// - 一个 future 完成后，把对应字段设为 `None` 原地 drop 它（不是 move 它）。
pub struct Join2<A: Future, B: Future> {
    first: Option<A>,
    second: Option<B>,
    first_output: Option<A::Output>,
    second_output: Option<B::Output>,
}

impl<A: Future, B: Future> Join2<A, B> {
    /// 包装两个 future；此时它们还未被 poll，也还未被 pin。
    pub fn new(first: A, second: B) -> Self {
        Self {
            first: Some(first),
            second: Some(second),
            first_output: None,
            second_output: None,
        }
    }
}

impl<A: Future, B: Future> Future for Join2<A, B> {
    type Output = (A::Output, B::Output);

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        // SAFETY: 下面只把 Pin 投影到 `first` / `second` 两个结构固定字段，且只在它们为 Some 时
        // 投影；`get_unchecked_mut` 得到的 `this` 不用于移动这两个字段。字段置为 None 是原地
        // drop（drop 也发生在原地址），满足 Pin 的 drop 保证。`*_output` 从不接受 Pin 投影，
        // 因此可以自由 take。
        let this = unsafe { self.get_unchecked_mut() };

        if let Some(first) = this.first.as_mut() {
            // SAFETY: 见上；first 自进入 Some 后地址不再改变。
            let pinned_first = unsafe { Pin::new_unchecked(first) };
            let finished = match pinned_first.poll(cx) {
                Poll::Ready(output) => Some(output),
                Poll::Pending => None,
            };
            if let Some(output) = finished {
                this.first_output = Some(output);
                this.first = None;
            }
        }

        if let Some(second) = this.second.as_mut() {
            // SAFETY: 同上；second 也是结构固定字段。
            let pinned_second = unsafe { Pin::new_unchecked(second) };
            let finished = match pinned_second.poll(cx) {
                Poll::Ready(output) => Some(output),
                Poll::Pending => None,
            };
            if let Some(output) = finished {
                this.second_output = Some(output);
                this.second = None;
            }
        }

        // 输出不参与结构固定，可以安全地移动出来；没凑齐就放回去等待下次 poll。
        match (this.first_output.take(), this.second_output.take()) {
            (Some(first), Some(second)) => Poll::Ready((first, second)),
            (first, second) => {
                this.first_output = first;
                this.second_output = second;
                Poll::Pending
            }
        }
    }
}

/// 用 [`Join2`] 同时跑两个 future：两个都先 `Pending` 一次，再一起完成。
pub fn join_demo() -> (u32, &'static str) {
    let first = async {
        YieldNow::default().await;
        21 + 21
    };
    let second = async {
        YieldNow::default().await;
        "joined"
    };
    block_on(Join2::new(first, second))
}

// ===========================================================================
// 五、Pin 与栈上固定
// ===========================================================================

/// 下面这段 `compile_fail` 说明：`async` 块生成的 future 是 `!Unpin`，
/// 不能用要求 `Unpin` 的 `Pin::new` 固定，必须 `Box::pin` 或 `pin!`：
///
/// ```compile_fail,E0277
/// let fut = async { 1 };
/// let mut fut = fut;
/// let _pinned = std::pin::Pin::new(&mut fut);
/// ```
///
/// 正确做法：`std::pin::pin!` 在栈上固定，不分配堆内存。
pub fn pin_stack_demo() -> i32 {
    let future = add_then_double(20, 1);
    let mut pinned = std::pin::pin!(future);
    let mut context = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(value) = pinned.as_mut().poll(&mut context) {
            break value;
        }
        std::thread::yield_now();
    }
}

/// 运行入口：打印本模块各演示的返回值。
pub fn demo() {
    let (count, wakes) = block_on_counting_wakes(Countdown::new(3));
    println!("-- Countdown::new(3)：共 poll {count} 次，waker 被唤醒 {wakes} 次");
    println!("-- YieldNow：{:?}", block_on(YieldNow::default()));
    println!("-- add_then_double(1, 2) = {}", async_fn_demo());

    let (sum, scaled) = async_closure_demo();
    println!("-- async 闭包：add(1,2) = {sum}，scale({sum}) = {scaled}");
    println!(
        "-- trait 中的 async fn：StepCounter(5).count_to(100) = {}",
        async_trait_demo()
    );
    println!(
        "-- Box::pin 递归/循环 future：1+2+3+4 = {}",
        boxed_recursion_demo()
    );

    let (left, right) = join_demo();
    println!("-- Join2：({left}, {right:?})");
    println!(
        "-- pin! 栈上固定 future：add_then_double(20, 1) = {}",
        pin_stack_demo()
    );

    // 额外演示：Countdown 结构体本身可在 poll 后读取 polls 字段，但被 pin 后就不能再移动。
    let mut countdown = Box::pin(Countdown::new(1));
    let mut context = Context::from_waker(Waker::noop());
    let _ = countdown.as_mut().poll(&mut context);
    let _ = countdown.as_mut().poll(&mut context);
    println!(
        "-- Box::pin(Countdown::new(1)) 被 poll 了 {} 次后完成",
        countdown.polls()
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn countdown_polls_step_by_step() {
        assert_eq!(block_on(Countdown::new(0)), 1);

        let (polls, wakes) = block_on_counting_wakes(Countdown::new(3));
        assert_eq!(polls, 4); // remaining: 3 -> 2 -> 1 -> 0 各一次 Pending，再 Ready 一次
        assert_eq!(wakes, 3);

        // 也可以手动 poll：验证 Future 的“每次只前进一步”。
        let mut future = Box::pin(Countdown::new(1));
        let counter = Arc::new(CountingWake::default());
        let waker = Waker::from(Arc::clone(&counter));
        let mut context = Context::from_waker(&waker);
        // remaining 1 -> 0 时返回 Pending 并唤醒一次；下一次 poll 发现 remaining == 0 才 Ready。
        assert!(matches!(future.as_mut().poll(&mut context), Poll::Pending));
        assert_eq!(future.as_mut().poll(&mut context), Poll::Ready(2));
        assert_eq!(counter.wakes(), 1);
    }

    #[test]
    fn yield_now_yields_exactly_once() {
        let (output, wakes) = block_on_counting_wakes(YieldNow::default());
        assert_eq!(output, ());
        assert_eq!(wakes, 1);
    }

    #[test]
    fn async_fn_and_async_closure() {
        assert_eq!(async_fn_demo(), 6);
        assert_eq!(async_closure_demo(), (3, 30));
        assert_eq!(async_trait_demo(), 5);
    }

    #[test]
    fn join2_completes_both_futures() {
        assert_eq!(join_demo(), (42, "joined"));

        // 两边 poll 次数不同也能组合：一个立即完成，一个先让出一次。
        let (value, polls) = block_on_counting_wakes(Join2::new(async { 7u32 }, Countdown::new(2)));
        assert_eq!(value, (7, 3));
        // Join2 自身不产生 wake；只有 Countdown 的 2 次 Pending 触发 waker。
        assert_eq!(polls, 2);
    }

    #[test]
    fn stack_pinning_and_boxed_recursion() {
        assert_eq!(pin_stack_demo(), 42);
        assert_eq!(boxed_recursion_demo(), 10);
    }
}
