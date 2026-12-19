//! # Nomicon 06 · Drop Check、Exception Safety 与 Leak Amplification
//!
//! **对应阅读**：[Drop Check](https://nomicon.purewhite.io/dropck.html)、[Exception Safety](https://nomicon.purewhite.io/exception-safety.html)、[Unwinding](https://nomicon.purewhite.io/unwinding.html)
//!
//! ## 先带走这三件事
//!
//! 1. **Drop 顺序**：局部变量按声明逆序；结构体先执行 `Drop::drop`，再按**字段声明顺序** drop 字段；
//!    数组/元组按从前到后。`let _ = value;` 立刻丢弃，`let _guard = value;` 活到作用域末尾。
//! 2. **panic 默认是 unwind**：栈展开会逐个 drop 仍存活的局部变量。若 `Drop::drop` 在展开过程中再 panic，
//!    进程直接 abort（双重 panic）。线程 panic 后 `Mutex` 会中毒；线程边界用 `catch_unwind` 或 `join` 隔离。
//! 3. **泄漏是安全的（safe），不是 UB**：`mem::forget`、`Box::leak`、`Rc` 循环引用都会泄漏；
//!    但 `unsafe` 代码不能假设“析构函数一定运行”来维护内存安全（否则 `mem::forget` 就能触发 UB）。
//!
//! ## 代码地图
//!
//! - [`drop_order_demo`]：局部变量逆序 + `let _` 立即丢弃。
//! - [`struct_field_order_demo`]：结构体 `Drop::drop` 在字段之前，字段按声明顺序。
//! - [`unwind_runs_drop`]：`catch_unwind` 捕获 panic，guard 在展开时仍被 drop。
//! - [`leak_is_safe_demo`]：`mem::forget` 与 `ManuallyDrop`。
//! - [`make_cycle`]：`Rc` 循环引用造成泄漏；用 `Weak` 可以打破（见 TRPL 第 15 章 `Node`）。
//! - [`Cleanup`]：手写 scope guard（1.100 的标准库版是 `std::mem::DropGuard`，见 `modern`）。
//!
//! ## 关于 `catch_unwind`
//!
//! `catch_unwind` 要求闭包是 `UnwindSafe`；`&mut T` / `RefCell` 等类型默认不实现它，
//! 因为展开后它们可能处于“部分修改”状态。用 `AssertUnwindSafe` 表示你已经检查过不变量。
//! 注意：若项目设置 `panic = "abort"`，任何 panic 都直接终止进程，`catch_unwind` 无效。
//!
//! ## 运行
//!
//! `cargo run --bin tour -- nomicon 06`；测试：`cargo test nomicon::n06_drop_unwind`

use std::cell::{Cell, RefCell};
use std::mem::{ManuallyDrop, forget};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::rc::{Rc, Weak};

/// 丢弃日志。
#[derive(Clone, Debug)]
pub struct DropLog {
    entries: Rc<RefCell<Vec<&'static str>>>,
}

impl DropLog {
    /// 新建空日志。
    pub fn new() -> Self {
        Self {
            entries: Rc::new(RefCell::new(Vec::new())),
        }
    }

    /// 创建受追踪值。
    pub fn tracked(&self, label: &'static str) -> Tracked {
        Tracked {
            label,
            log: self.clone(),
        }
    }

    /// 读取记录。
    pub fn entries(&self) -> Vec<&'static str> {
        self.entries.borrow().clone()
    }
}

impl Default for DropLog {
    fn default() -> Self {
        Self::new()
    }
}

/// 离开作用域时往日志写入标签的值。
#[derive(Debug)]
pub struct Tracked {
    label: &'static str,
    log: DropLog,
}

impl Drop for Tracked {
    fn drop(&mut self) {
        self.log.entries.borrow_mut().push(self.label);
    }
}

/// 带自定义 Drop 的结构体：先跑 `Drop::drop`，再按声明顺序 drop `first`、`second`。
// 这两个字段只用于在 drop 时写日志、从不被读取，因此允许 dead_code。
#[allow(dead_code)]
pub struct WithDrop {
    log: DropLog,
    first: Tracked,
    second: Tracked,
}

impl Drop for WithDrop {
    fn drop(&mut self) {
        self.log.entries.borrow_mut().push("WithDrop::drop");
    }
}

/// 局部变量按声明逆序丢弃；`let _` 立即丢弃。
pub fn drop_order_demo() -> Vec<&'static str> {
    let log = DropLog::new();
    {
        let _a = log.tracked("a");
        let _b = log.tracked("b");
        let _ = log.tracked("immediate");
        let _c = log.tracked("c");
    }
    log.entries()
}

/// 结构体字段丢弃顺序：`WithDrop::drop` → `first` → `second` → 外层局部变量 `local`。
pub fn struct_field_order_demo() -> Vec<&'static str> {
    let log = DropLog::new();
    {
        let _local = log.tracked("local");
        let _with = WithDrop {
            log: log.clone(),
            first: log.tracked("first"),
            second: log.tracked("second"),
        };
    }
    log.entries()
}

/// 在 panic 展开时，仍存活的 guard 也会被 drop；用 `catch_unwind` 接住 panic。
pub fn unwind_runs_drop() -> Vec<&'static str> {
    let log = DropLog::new();
    let log_for_closure = log.clone();
    let result = catch_unwind(AssertUnwindSafe(move || {
        let _guard = log_for_closure.tracked("unwind_guard");
        let _temporary = log_for_closure.tracked("also_dropped");
        panic!("故意 panic 以观察栈展开");
    }));
    assert!(result.is_err(), "panic 应被 catch_unwind 捕获");
    log.entries()
}

/// 手写 scope guard：离开作用域（正常返回或 panic 展开）时运行闭包。
pub struct Cleanup<F: FnOnce()> {
    function: Option<F>,
}

impl<F: FnOnce()> Cleanup<F> {
    /// 创建 guard。
    pub fn new(function: F) -> Self {
        Self {
            function: Some(function),
        }
    }

    /// 取消清理并取出闭包（如果还想执行它，需要自己调用）。
    pub fn cancel(mut self) -> F {
        self.function.take().expect("Cleanup 只能 cancel 一次")
    }
}

impl<F: FnOnce()> Drop for Cleanup<F> {
    fn drop(&mut self) {
        if let Some(function) = self.function.take() {
            function();
        }
    }
}

/// `mem::forget` 与 `ManuallyDrop`：主动管理析构。
pub fn leak_is_safe_demo() -> (usize, usize) {
    let drops = Rc::new(Cell::new(0));
    struct Counter(Rc<Cell<usize>>);
    impl Drop for Counter {
        fn drop(&mut self) {
            self.0.set(self.0.get() + 1);
        }
    }

    // 1. mem::forget：值永远不会被 drop（内存泄漏），但程序仍然内存安全。
    let leaked = Counter(Rc::clone(&drops));
    forget(leaked);
    let after_forget = drops.get();

    // 2. ManuallyDrop：我们自己决定何时 drop。
    let mut manual = ManuallyDrop::new(Counter(Rc::clone(&drops)));
    // SAFETY: manual 尚未被 drop 过；此后不再使用 manual。
    unsafe { ManuallyDrop::drop(&mut manual) };
    let after_manual = drops.get();
    (after_forget, after_manual)
}

/// 用 `Cleanup` 演示：无论函数正常返回还是 panic，清理都会执行。
pub fn cleanup_demo(should_panic: bool) -> usize {
    let count = Rc::new(Cell::new(0));
    let count_for_guard = Rc::clone(&count);
    let result = catch_unwind(AssertUnwindSafe(|| {
        let _cleanup = Cleanup::new(move || {
            count_for_guard.set(count_for_guard.get() + 1);
        });
        if should_panic {
            panic!("cleanup 也要运行");
        }
    }));
    assert_eq!(result.is_ok(), !should_panic);
    count.get()
}

/// 循环引用节点。
pub struct CycleNode {
    /// 节点名。
    pub name: &'static str,
    /// 指向下一个节点的强引用。
    pub next: RefCell<Option<Rc<CycleNode>>>,
}

/// 创建 `a <-> b` 的 `Rc` 循环，返回指向 `a` 的弱引用。
///
/// 外部所有强引用都离开作用域后，`a`、`b` 的强计数仍各为 1（互相引用），所以都不会 drop——泄漏。
/// 把其中一个字段改成 `Weak<CycleNode>` 即可打破循环。
pub fn make_cycle() -> Weak<CycleNode> {
    let a = Rc::new(CycleNode {
        name: "a",
        next: RefCell::new(None),
    });
    let b = Rc::new(CycleNode {
        name: "b",
        next: RefCell::new(None),
    });
    *a.next.borrow_mut() = Some(Rc::clone(&b));
    *b.next.borrow_mut() = Some(Rc::clone(&a));
    Rc::downgrade(&a)
}

/// 演示。
pub fn demo() {
    println!("[n06] local drop order = {:?}", drop_order_demo());
    println!("[n06] struct field order = {:?}", struct_field_order_demo());
    println!("[n06] unwind drops guard = {:?}", unwind_runs_drop());
    println!(
        "[n06] cleanup(false) = {}，cleanup(true) = {}",
        cleanup_demo(false),
        cleanup_demo(true)
    );
    println!(
        "[n06] leak demo (after_forget, after_manual) = {:?}",
        leak_is_safe_demo()
    );

    let weak = make_cycle();
    println!(
        "[n06] Rc 循环：strong_count={}，upgrade 成功={}（节点泄漏但安全）",
        weak.strong_count(),
        weak.upgrade().is_some()
    );
    // 打破循环：从弱引用 upgrade 后清空 next，使两个节点可以被释放。
    if let Some(node_a) = weak.upgrade() {
        if let Some(node_b) = node_a.next.borrow_mut().take() {
            node_b.next.borrow_mut().take();
        }
        drop(node_a);
    }
    println!("[n06] 打破循环后强引用剩余 = {}", weak.strong_count());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_drop_order_is_reverse_and_underscore_is_immediate() {
        assert_eq!(drop_order_demo(), vec!["immediate", "c", "b", "a"]);
    }

    #[test]
    fn struct_drop_runs_before_fields_in_declaration_order() {
        assert_eq!(
            struct_field_order_demo(),
            vec!["WithDrop::drop", "first", "second", "local"]
        );
    }

    #[test]
    fn unwinding_drops_live_values() {
        // 后声明先 drop：also_dropped -> unwind_guard。
        assert_eq!(unwind_runs_drop(), vec!["also_dropped", "unwind_guard"]);
    }

    #[test]
    fn cleanup_guard_runs_on_normal_and_panic_paths() {
        assert_eq!(cleanup_demo(false), 1);
        assert_eq!(cleanup_demo(true), 1);

        let flag = Rc::new(Cell::new(false));
        let flag_clone = Rc::clone(&flag);
        {
            let guard = Cleanup::new(move || flag_clone.set(true));
            let _function = guard.cancel(); // 取消后闭包被取出，drop 时不会执行
        }
        assert!(!flag.get());
    }

    #[test]
    fn forget_leaks_but_manual_drop_runs_once() {
        assert_eq!(leak_is_safe_demo(), (0, 1));
    }

    #[test]
    fn rc_cycle_leaks_until_broken() {
        let weak = make_cycle();
        // 函数返回后 a/b 仍互相持有，强计数为 1，升级成功。
        assert_eq!(weak.strong_count(), 1);
        let a = weak.upgrade().expect("循环中的 a 未被释放");
        assert_eq!(a.name, "a");
        let b = a.next.borrow().as_ref().cloned().expect("a -> b");
        assert_eq!(b.next.borrow().as_ref().map(|next| next.name), Some("a"));
    }

    #[test]
    fn assert_unwind_safe_allows_mutating_state_after_checked_panic() {
        let mut data = vec![1, 2];
        let result = catch_unwind(AssertUnwindSafe(|| {
            data.push(3);
            panic!("after push");
        }));
        assert!(result.is_err());
        // AssertUnwindSafe 的承诺：我们接受 data 可能停在中间状态，但这里 push 已完成且 Vec 仍有效。
        assert_eq!(data, vec![1, 2, 3]);
    }
}
