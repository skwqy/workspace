//! # TRPL 第 16 章 · 无畏并发
//!
//! **对应阅读**：[无畏并发](https://kaisery.github.io/trpl-zh-cn/ch16-00-fearless-concurrency.html)
//!
//! ## 先带走这三件事
//!
//! 1. `thread::spawn` 的闭包必须是 `move`（通常）且 `'static`：线程可能比创建它的函数活得久，
//!    不能借用栈上的局部变量。想借用局部数据，用 `thread::scope`（1.63 稳定）。
//! 2. 线程间传消息用 `mpsc::channel`（多生产者、单消费者）；共享状态用 `Arc<Mutex<T>>` 或 `Arc<RwLock<T>>`。
//! 3. **`MutexGuard` 不要跨 `.await` 持有**（在异步代码里会阻塞整个 executor，tokio 的锁另说）。
//!    锁中毒：持锁线程 panic 后 `lock()` 返回 `Err(PoisonError)`，不会静默给出坏数据。
//!
//! ## 代码地图
//!
//! - [`spawn_sum`]：`thread::spawn` + `move` + `join`。
//! - [`scope_increment`]：`thread::scope` 直接借用栈上的 `&mut [i32]`，无需 `Arc`。
//! - [`channel_collect`]：多生产者通过 `mpsc` 向一个消费者发送，`Sender` 全部 drop 后接收循环结束。
//! - [`shared_counter`]：`Arc<Mutex<usize>>` 多线程自增；[`rwlock_demo`]：读多写少。
//! - [`atomic_counter`]：`AtomicUsize::fetch_add(..., Ordering::Relaxed)` 的最简单计数。
//!
//! ## 常见坑
//!
//! - 忘写 `move`：报错 E0373 “closure may outlive the current function, but it borrows ...”。
//! - 多线程里 `Rc<RefCell<T>>` 不是 `Send`/`Sync`：编译期就拒绝（见 Nomicon `n08_concurrency`）。
//! - 锁顺序不一致会死锁；临界区里不要做长时间 IO / 阻塞操作。
//! - `RwLock` 读锁也可能被写者饥饿问题影响，高竞争场景要评估公平性。
//! - `mpsc` 是单消费者；需要多消费者时给 `Receiver` 套 `Arc<Mutex<_>>`，或用 crossbeam/flume。
//!
//! ## 运行
//!
//! `cargo run --bin tour -- 16`；测试：`cargo test trpl::ch16_concurrency`

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::thread;

/// 在子线程求和，`join` 等待结果。
pub fn spawn_sum(values: Vec<i64>) -> i64 {
    let handle = thread::spawn(move || values.iter().sum::<i64>());
    handle.join().expect("求和线程不应 panic")
}

/// `thread::scope`：子线程借用外层栈上的数据，作用域结束自动 join。
pub fn scope_increment(data: &mut [i32]) {
    thread::scope(|scope| {
        for chunk in data.chunks_mut(2) {
            scope.spawn(move || {
                for value in chunk {
                    *value += 1;
                }
            });
        }
    });
}

/// 两个生产者、一个消费者，返回排序后的全部消息。
pub fn channel_collect() -> Vec<String> {
    let (tx, rx) = mpsc::channel::<String>();
    let tx_a = tx.clone();
    let tx_b = tx.clone();

    let producer_a = thread::spawn(move || {
        for index in 0..3 {
            tx_a.send(format!("a-{index}")).expect("接收端还活着");
        }
        // tx_a 在这里 drop
    });
    let producer_b = thread::spawn(move || {
        for index in 0..2 {
            tx_b.send(format!("b-{index}")).expect("接收端还活着");
        }
    });

    // 注意：主线程必须 drop 原始的 tx，否则 `for message in rx` 会一直等下去。
    drop(tx);
    let mut messages: Vec<String> = rx.iter().collect();
    producer_a.join().expect("producer_a 不应 panic");
    producer_b.join().expect("producer_b 不应 panic");
    messages.sort_unstable();
    messages
}

/// `Arc<Mutex<usize>>` 多线程计数：每个线程加 `per_thread` 次。
pub fn shared_counter(threads: usize, per_thread: usize) -> usize {
    let counter = Arc::new(Mutex::new(0usize));
    let mut handles = Vec::with_capacity(threads);
    for _ in 0..threads {
        let counter = Arc::clone(&counter);
        handles.push(thread::spawn(move || {
            for _ in 0..per_thread {
                // 锁只保护这一小段，guard 在花括号结束时释放。
                let mut guard = counter.lock().expect("锁未中毒");
                *guard += 1;
            }
        }));
    }
    for handle in handles {
        handle.join().expect("计数线程不应 panic");
    }
    *counter.lock().expect("锁未中毒")
}

/// `RwLock`：一个写线程写三次，随后两个读线程读取。
pub fn rwlock_demo() -> (Vec<String>, Vec<String>) {
    use std::sync::RwLock;
    let data = Arc::new(RwLock::new(Vec::<String>::new()));
    let writer = {
        let data = Arc::clone(&data);
        thread::spawn(move || {
            for index in 0..3 {
                let mut guard = data.write().expect("写锁未中毒");
                guard.push(format!("item-{index}"));
            }
        })
    };
    writer.join().expect("写线程不应 panic");

    let mut readers = Vec::new();
    for _ in 0..2 {
        let data = Arc::clone(&data);
        readers.push(thread::spawn(move || {
            let guard = data.read().expect("读锁未中毒");
            guard.clone()
        }));
    }
    let snapshots: Vec<Vec<String>> = readers
        .into_iter()
        .map(|handle| handle.join().expect("读线程不应 panic"))
        .collect();
    let first = snapshots[0].clone();
    let second = snapshots[1].clone();
    (first, second)
}

/// 原子计数：`Relaxed` 只保证原子性、不建立跨变量顺序；单纯计数用 `Relaxed` 足够。
pub fn atomic_counter(threads: usize, per_thread: usize) -> usize {
    let counter = Arc::new(AtomicUsize::new(0));
    let mut handles = Vec::with_capacity(threads);
    for _ in 0..threads {
        let counter = Arc::clone(&counter);
        handles.push(thread::spawn(move || {
            for _ in 0..per_thread {
                counter.fetch_add(1, Ordering::Relaxed);
            }
        }));
    }
    for handle in handles {
        handle.join().expect("原子计数线程不应 panic");
    }
    counter.load(Ordering::Relaxed)
}

/// 演示。
pub fn demo() {
    println!(
        "[ch16] spawn_sum(1..=100) = {}",
        spawn_sum((1..=100).collect())
    );
    let mut data = vec![0; 6];
    scope_increment(&mut data);
    println!("[ch16] scope_increment = {data:?}");
    println!("[ch16] channel_collect = {:?}", channel_collect());
    println!("[ch16] shared_counter(4, 250) = {}", shared_counter(4, 250));
    let (first, second) = rwlock_demo();
    println!("[ch16] rwlock readers see = {first:?} / {second:?}");
    println!("[ch16] atomic_counter(4, 250) = {}", atomic_counter(4, 250));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spawn_moves_vec_and_joins() {
        assert_eq!(spawn_sum(vec![1, 2, 3, 4]), 10);
        assert_eq!(spawn_sum(Vec::new()), 0);
    }

    #[test]
    fn scoped_threads_borrow_stack_data() {
        let mut data = vec![0; 6];
        scope_increment(&mut data);
        assert_eq!(data, vec![1, 1, 1, 1, 1, 1]);
    }

    #[test]
    fn channel_receives_all_messages_after_senders_drop() {
        let messages = channel_collect();
        assert_eq!(messages, vec!["a-0", "a-1", "a-2", "b-0", "b-1"]);
    }

    #[test]
    fn mutex_and_atomic_counters_match() {
        assert_eq!(shared_counter(4, 250), 1000);
        assert_eq!(atomic_counter(4, 250), 1000);
    }

    #[test]
    fn rwlock_allows_concurrent_readers() {
        let (first, second) = rwlock_demo();
        assert_eq!(first, vec!["item-0", "item-1", "item-2"]);
        assert_eq!(second, first);
    }

    #[test]
    fn mutex_poisoning_is_observable() {
        let mutex = Arc::new(Mutex::new(0usize));
        let mutex_for_thread = Arc::clone(&mutex);
        let result = thread::spawn(move || {
            let mut guard = mutex_for_thread.lock().expect("首次加锁成功");
            *guard = 1;
            panic!("故意在持锁时 panic");
        })
        .join();
        assert!(result.is_err());

        // 注意：千万不要把 `mutex.lock()` 的 Err（里面装着已加锁的 MutexGuard）存进变量还继续用锁，
        // 否则第一个 guard 没释放，第二次 lock 会永久阻塞——直接对临时值断言即可。
        assert!(mutex.lock().is_err());
        // 确认数据仍完整后，可以显式取出内部值继续使用。
        let recovered = mutex.lock().unwrap_err().into_inner();
        assert_eq!(*recovered, 1);
    }
}
