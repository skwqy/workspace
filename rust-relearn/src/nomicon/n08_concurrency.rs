//! # Nomicon 08 · Concurrency：`UnsafeCell`、原子、`Send` / `Sync`
//!
//! **对应阅读**：[Concurrency](https://nomicon.purewhite.io/concurrency.html)、[Send and Sync](https://nomicon.purewhite.io/send-and-sync.html)、[Atomics](https://doc.rust-lang.org/std/sync/atomic/)
//!
//! ## 先带走这三件事
//!
//! 1. **`UnsafeCell<T>` 是唯一合法获得内部可变性的入口**（`&UnsafeCell<T> -> *mut T`）。
//!    它让 `T` **不再是 `Sync`**；`Cell` / `RefCell` / `Mutex` 都建在它之上。
//! 2. **`Send`：值可以移动到另一个线程；`Sync`：`&T` 可以在多个线程共享**。
//!    它们都是 `unsafe trait`：手写 `unsafe impl` 等于承诺并发访问不会导致数据竞争。
//!    - `Rc`：`!Send + !Sync`；`Arc<T>`：`T: Send + Sync` 时 `Send + Sync`。
//!    - `RefCell<T>` / `Cell<T>`：`T: Send` 时 `Send`，但 **`!Sync`**。
//!    - `Mutex<T>`：`T: Send` 时 `Send + Sync`；`RwLock<T>`：`Sync` 需要 `T: Send + Sync`。
//!    - `MutexGuard` / `RwLockReadGuard` 等：通常 `!Send`。
//! 3. **原子内存序**：`Relaxed` 只保证原子性；`Release` 写 + `Acquire` 读配对可建立 happens-before，
//!    让一个线程的普通写入对另一个线程可见。没有同步时读普通数据是数据竞争（UB）。
//!
//! ## 代码地图
//!
//! - [`SpinLock`]：`AtomicBool + UnsafeCell<T>` 实现的最小自旋锁；`unsafe impl Sync` 附安全论证。
//! - [`release_acquire_demo`]：经典“写数据 → `Release` 置标志 → `Acquire` 读标志 → 读数据”。
//! - [`ordering_summary`]：五种 `Ordering` 的一句话说明。
//! - [`basic_atomics_demo`]：`fetch_add` / `compare_exchange` / `swap`。
//!
//! ## 为什么 `Rc` 不能跨线程（编译期就报错）
//!
//! ```compile_fail,E0277
//! use std::rc::Rc;
//! fn require_send<T: Send>(_: T) {}
//! let value = Rc::new(42);
//! require_send(value); // 错误：`Rc<i32>` cannot be sent between threads safely
//! ```
//!
//! ```compile_fail,E0277
//! use std::cell::RefCell;
//! fn require_sync<T: Sync>() {}
//! require_sync::<RefCell<i32>>(); // 错误：`RefCell<i32>` cannot be shared between threads safely
//! ```
//!
//! ## 运行
//!
//! `cargo run --bin tour -- nomicon 08`；测试：`cargo test nomicon::n08_concurrency`

use std::cell::UnsafeCell;
use std::hint::spin_loop;
use std::ops::{Deref, DerefMut};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::thread;

/// 最小自旋锁。
pub struct SpinLock<T> {
    locked: AtomicBool,
    value: UnsafeCell<T>,
}

// SAFETY: `SpinLock` 保证同一时刻最多只有一个 guard 持有对 `UnsafeCell<T>` 的可变访问；
// `lock` 用 `Acquire` 获取、guard 的 `Drop` 用 `Release` 释放，建立必要的同步关系。
// 只有 `T: Send` 时才能把 T 的所有权/独占访问移到别的线程，因此约束是 `T: Send`。
unsafe impl<T: Send> Sync for SpinLock<T> {}

impl<T> SpinLock<T> {
    /// 创建未锁定的自旋锁。
    pub const fn new(value: T) -> Self {
        Self {
            locked: AtomicBool::new(false),
            value: UnsafeCell::new(value),
        }
    }

    /// 获取锁（忙等直到成功）。
    pub fn lock(&self) -> SpinLockGuard<'_, T> {
        while self
            .locked
            .compare_exchange_weak(false, true, Ordering::Acquire, Ordering::Relaxed)
            .is_err()
        {
            while self.locked.load(Ordering::Relaxed) {
                spin_loop();
            }
        }
        SpinLockGuard { lock: self }
    }

    /// 尝试获取锁，不等待。
    pub fn try_lock(&self) -> Option<SpinLockGuard<'_, T>> {
        self.locked
            .compare_exchange(false, true, Ordering::Acquire, Ordering::Relaxed)
            .ok()
            .map(|_| SpinLockGuard { lock: self })
    }
}

impl<T: Default> Default for SpinLock<T> {
    fn default() -> Self {
        Self::new(T::default())
    }
}

/// 自旋锁 guard：离开作用域自动释放（Release）。
pub struct SpinLockGuard<'a, T> {
    lock: &'a SpinLock<T>,
}

impl<T> Deref for SpinLockGuard<'_, T> {
    type Target = T;

    fn deref(&self) -> &T {
        // SAFETY: guard 存活期间独占锁；没有其他 guard 可同时存在，且 UnsafeCell 的访问
        // 受 Acquire/Release 保护，非原子读写不会与其他线程并发。
        unsafe { &*self.lock.value.get() }
    }
}

impl<T> DerefMut for SpinLockGuard<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        // SAFETY: guard 有 &mut self，独占访问权；锁同样保证没有其他线程访问。
        unsafe { &mut *self.lock.value.get() }
    }
}

impl<T> Drop for SpinLockGuard<'_, T> {
    fn drop(&mut self) {
        self.lock.locked.store(false, Ordering::Release);
    }
}

/// 用 `Release`/`Acquire` 建立 happens-before：读线程看到 `ready = true` 时，必然看到 `data = 42`。
pub fn release_acquire_demo() -> usize {
    let data = Arc::new(AtomicUsize::new(0));
    let ready = Arc::new(AtomicBool::new(false));

    let data_for_writer = Arc::clone(&data);
    let ready_for_writer = Arc::clone(&ready);
    let writer = thread::spawn(move || {
        data_for_writer.store(42, Ordering::Relaxed); // 普通写入
        ready_for_writer.store(true, Ordering::Release); // 发布：之前的所有写入对 Acquire 可见
    });

    // 等待发布信号；Acquire 与 Release 配对。
    while !ready.load(Ordering::Acquire) {
        spin_loop();
    }
    let observed = data.load(Ordering::Relaxed);
    writer.join().expect("写线程不应 panic");
    observed
}

/// 原子操作基础演示：fetch_add / compare_exchange / swap。
pub fn basic_atomics_demo() -> (usize, bool, usize) {
    let counter = AtomicUsize::new(10);
    let previous = counter.fetch_add(5, Ordering::Relaxed);
    // 期望把 15 改成 100，成功返回 Ok(15)。
    let exchanged = counter
        .compare_exchange(15, 100, Ordering::AcqRel, Ordering::Relaxed)
        .is_ok();
    // 失败的 CAS 不会修改值。
    let failed = counter
        .compare_exchange(15, 200, Ordering::AcqRel, Ordering::Relaxed)
        .is_err();
    let final_value = counter.swap(7, Ordering::AcqRel);
    (previous, exchanged && failed, final_value)
}

/// 五种内存序的一句话说明。
pub fn ordering_summary() -> [(&'static str, &'static str); 5] {
    [
        (
            "Relaxed",
            "只保证该原子的操作是原子的，不建立跨变量/跨线程顺序；计数最常用",
        ),
        (
            "Acquire",
            "读操作：之后的读写不会被重排到它前面；与 Release 配对",
        ),
        ("Release", "写操作：之前的读写不会被重排到它后面；发布数据"),
        (
            "AcqRel",
            "读改写操作同时具备 Acquire 与 Release；CAS/swap 常用",
        ),
        (
            "SeqCst",
            "所有线程看到同一个全局顺序，最强也最慢；拿不准时的保守选择",
        ),
    ]
}

/// 演示。
pub fn demo() {
    let lock = SpinLock::new(0usize);
    thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                for _ in 0..1000 {
                    *lock.lock() += 1;
                }
            });
        }
    });
    println!("[n08] SpinLock 累加 4×1000 = {}", *lock.lock());

    println!("[n08] release/acquire 观察值 = {}", release_acquire_demo());
    let (previous, both_cas_ok, final_value) = basic_atomics_demo();
    println!(
        "[n08] fetch_add 旧值={previous}，CAS 成功+失败检测={both_cas_ok}，swap 返回={final_value}"
    );

    let gate = SpinLock::new(vec![1, 2, 3]);
    let mut guard = gate.lock();
    guard.push(4);
    assert!(gate.try_lock().is_none(), "同一线程持锁时 try_lock 应失败");
    let snapshot = guard.clone();
    drop(guard);
    assert!(gate.try_lock().is_some());
    println!("[n08] guard 操作后的值 = {snapshot:?}");

    for (ordering, description) in ordering_summary() {
        println!("[n08] {ordering}: {description}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn spin_lock_serializes_increments_across_threads() {
        let lock = SpinLock::new(0usize);
        thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| {
                    for _ in 0..500 {
                        *lock.lock() += 1;
                    }
                });
            }
        });
        assert_eq!(*lock.lock(), 2000);
    }

    #[test]
    fn spin_lock_try_lock_respects_exclusivity() {
        let lock = SpinLock::new(String::from("start"));
        let mut guard = lock.lock();
        guard.push('!');
        assert!(lock.try_lock().is_none());
        let snapshot = guard.clone();
        drop(guard);
        assert_eq!(snapshot, "start!");

        let mut second = lock.try_lock().expect("锁已释放");
        second.push('?');
        assert_eq!(*second, "start!?");
    }

    #[test]
    fn release_acquire_publishes_data() {
        for _ in 0..50 {
            assert_eq!(release_acquire_demo(), 42);
        }
    }

    #[test]
    fn basic_atomics_semantics() {
        // fetch_add(10,5): previous=10; CAS 15->100 成功; CAS 15->200 失败; swap(100->7) 返回 100。
        assert_eq!(basic_atomics_demo(), (10, true, 100));
    }

    #[test]
    fn ordering_table_complete() {
        let table = ordering_summary();
        assert_eq!(table.len(), 5);
        assert_eq!(table[0].0, "Relaxed");
    }
}
