//! # Modern 01 · Rust 2024 Edition 迁移对照
//!
//! 对应阅读：
//! - Rust Edition Guide（2024）：<https://doc.rust-lang.org/edition-guide/rust-2024/index.html>
//! - 本工程 `Cargo.toml` 里 `edition = "2024"`，下面每一条都能直接在新版编译器上验证。
//!
//! ## 先带走这三件事
//!
//! 1. **2024 主要改的是“危险/含糊写法”的默认规则**，不是新语法糖：
//!    `unsafe` 更显式、临时值更早释放、匹配绑定更少惊喜、`impl Trait` 捕获更完整。
//! 2. **升级不是靠人肉排查**：旧项目先 `cargo fix --edition`，再改 `Cargo.toml`，
//!    最后 `cargo clippy --all-targets` 把残留告警清零。
//! 3. **本文件里的 `compile_fail` 文档测试就是迁移时的报错样本**：
//!    `cargo test --doc` 会逐个确认它们“确实编译失败”，注释里写了替代写法。
//!
//! ## 2024 变化速查表
//!
//! | # | 变化 | 旧写法（2021 可用） | 2024 写法 |
//! |---|------|---------------------|-----------|
//! | 1 | `unsafe_op_in_unsafe_fn` 默认告警 | `unsafe fn` 里直接解引用裸指针 | 函数体内再写 `unsafe { ... }` + `// SAFETY:` |
//! | 2 | `extern` 块必须是 `unsafe extern` | `extern "C" { ... }` | `unsafe extern "C" { ... }` |
//! | 3 | FFI 导出属性要 `unsafe(...)` 包裹 | `#[no_mangle]` | `#[unsafe(no_mangle)]` |
//! | 4 | `static mut` 引用被拒绝 | `let r = &COUNTER;` | `&raw const COUNTER` / `&raw mut COUNTER` 或改用原子类型 |
//! | 5 | `if let` 临时值在进入 `else` 前就释放 | 可能活到 `else` 结束 | 见 [`if_let_temporaries_matched`] 与 [`if_let_temporaries_not_matched`] |
//! | 6 | 块尾表达式的临时值先于局部变量释放 | 先局部变量、再尾表达式临时值 | 见 [`tail_expression_temporary_drops_first`] |
//! | 7 | 匹配 Ergonomics 收紧：隐式借用模式里不能写 `mut` / `&` / `&mut` | `if let Some(mut x) = &opt` | 显式 `as_mut()` 或 `let x = *x;`，见 [`peek_copy`]/[`bump`] |
//! | 8 | RPIT 默认捕获作用域内**全部**生命周期参数 | `fn f(&[i32]) -> impl Iterator<Item=usize>` 不借参数 | 加 `+ use<>` 声明“不捕获任何东西”，见 [`indices`] |
//! | 9 | `gen` 成为保留关键字 | `let gen = 1;` | `let r#gen = 1;` 或换名 |
//! | 10 | `std::env::set_var` / `remove_var` 变成 `unsafe fn` | 直接调用 | 放进 `unsafe { ... }` 并保证没有并发访问环境变量 |
//! | 11 | `if let` 链（1.88 稳定，仅 2024 可用） | 嵌套 `if let` | `if let Some(a) = x && let Some(b) = y { ... }` |
//! | 12 | `expr` 宏片段不再匹配 `const {}` 与 `_` | `$e:expr` 可接 `_` | 用 `$e:expr_2021` 保持旧行为，或显式加分支 |
//!
//! > 注意：`let ... else`（1.65）、`impl Trait` 作为返回类型（1.26）、`async fn`（1.39）
//! > 都**不是** 2024 新东西，只是旧书写法里少用。真正 2024 专属的是第 11 条这种
//! > 依赖 edition 的语法开关。
//!
//! ## 代码地图
//!
//! - 临时值作用域：[`DropMark`]、[`TempSource`]、[`TempRef`] 三个小工具 + 三个 `*_temporaries_*` 函数。
//! - 匹配 Ergonomics：[`peek_copy`]、[`bump`]、[`first_even_ref`]。
//! - RPIT 精确捕获：[`indices`]、[`squares_up_to`]。
//! - `unsafe` 迁移：[`add_via_raw`]、[`raw_pointer_to_static_mut`]、[`increment_local_static`]。
//! - 保留字与 let 链：[`raw_identifier_demo`]、[`let_chains_login`]。
//!
//! ## 常见坑
//!
//! - 看到 “cannot mutably bind by value within an implicitly-borrowing pattern”
//!   **不是**你模式写错了，而是 2024 不再允许在隐式借用里加 `mut`；把解引用写显式即可。
//! - 看到 “use of mutable static is unsafe” 或 “creating a shared reference to mutable static”：
//!   前者是没进 `unsafe`，后者是进了 `unsafe` 也不该拿引用——改 `&raw const` 或 `Atomic*`。
//! - 看到 “cannot borrow `data` as mutable because it is also borrowed as immutable”
//!   且函数返回 `impl Iterator`：先看是不是 2024 的 RPIT 捕获变宽了，补 `+ use<>` 或 `+ use<'a>`。
//!
//! ## 运行
//!
//! ```text
//! cargo run --bin tour -- modern 01
//! cargo test --doc modern::m01_edition_2024
//! ```

use std::cell::RefCell;
use std::rc::Rc;

// ===========================================================================
// 一、临时值作用域（Temporary scope）
// ===========================================================================

/// 一个只在被 drop 时往共享日志里写一条记录的标记类型。
///
/// 用它把“谁在什么时候析构”变成可断言的数据，而不是靠肉眼读控制台输出。
#[derive(Debug)]
pub struct DropMark {
    label: &'static str,
    log: Rc<RefCell<Vec<&'static str>>>,
}

impl Drop for DropMark {
    fn drop(&mut self) {
        self.log.borrow_mut().push(self.label);
    }
}

/// 模式匹配成功：返回借用了临时值的 `Some`。
fn keep(mark: &DropMark) -> Option<&DropMark> {
    Some(mark)
}

/// 模式匹配失败：永远返回 `None`。
fn reject(_mark: &DropMark) -> Option<&DropMark> {
    None
}

/// 2024 规则：`if let` 的 scrutinee 临时值在**进入 `else` 之前**就被 drop。
///
/// 旧版（2021）里临时值可能活到整个 `if let` 表达式结束，导致 `else` 里还能观察到
/// 一个“本该已经销毁”的守卫对象；2024 统一改成更符合直觉的早释放。
/// 把日志 push 到 `Rc<RefCell<Vec<_>>>` 再 `Rc::try_unwrap` 取回，方便测试精确比较顺序。
pub fn if_let_temporaries_not_matched() -> Vec<&'static str> {
    let log = Rc::new(RefCell::new(Vec::new()));
    if let Some(_value) = reject(&DropMark {
        label: "scrutinee_temp",
        log: Rc::clone(&log),
    }) {
        log.borrow_mut().push("then");
    } else {
        log.borrow_mut().push("else");
    }
    Rc::try_unwrap(log).unwrap().into_inner()
}

/// 2024 规则对照：匹配**成功**时，临时值活到 `then` 分支结束（因为绑定可能借用了它）。
///
/// 所以日志顺序是 `["then", "then_end", "scrutinee_temp"]`：临时值在分支末尾才释放，
/// 并不是“一匹配就释放”。
pub fn if_let_temporaries_matched() -> Vec<&'static str> {
    let log = Rc::new(RefCell::new(Vec::new()));
    if let Some(value) = keep(&DropMark {
        label: "scrutinee_temp",
        log: Rc::clone(&log),
    }) {
        log.borrow_mut().push("then");
        // 绑定 `value: &DropMark` 仍指向临时值，这里读取它是合法的。
        assert_eq!(value.label, "scrutinee_temp");
        log.borrow_mut().push("then_end");
    } else {
        log.borrow_mut().push("else");
    }
    Rc::try_unwrap(log).unwrap().into_inner()
}

/// 临时值源对象：本身不实现 `Drop`，只用来生成带析构的 [`TempRef`]。
pub struct TempSource {
    label: &'static str,
    log: Rc<RefCell<Vec<&'static str>>>,
}

/// 借用了 [`TempSource`] 的 RAII 句柄，drop 时记录日志。
pub struct TempRef<'a>(&'a TempSource);

impl TempRef<'_> {
    /// 消费自身；参数 `self` 在函数返回时才 drop。
    fn consume(self) {}
}

impl Drop for TempRef<'_> {
    fn drop(&mut self) {
        self.0.log.borrow_mut().push(self.0.label);
    }
}

impl TempSource {
    fn get(&self) -> TempRef<'_> {
        TempRef(self)
    }
}

/// 2024 规则：块尾表达式的临时值**先于**块内局部变量被 drop。
///
/// 块尾的 `source.get().consume()` 里，`TempRef` 是尾表达式产生的临时值。
/// - 2021：尾表达式临时值会被推迟到局部变量之后 drop；
/// - 2024：尾表达式临时值在尾表达式求值完后立刻 drop（先于 `_local` 与 `source`）。
///
/// 更危险的真实场景是锁守卫：尾表达式里临时创建的 `MutexGuard` 在 2024 会更早释放，
/// 如果别处依赖它“多活一会儿”，升级后会直接编译失败或逻辑变化——这是好事，早暴露。
pub fn tail_expression_temporary_drops_first() -> Vec<&'static str> {
    fn run(log: Rc<RefCell<Vec<&'static str>>>) {
        let source = TempSource {
            label: "tail_temp",
            log: Rc::clone(&log),
        };
        let _local = DropMark {
            label: "local",
            log: Rc::clone(&log),
        };
        // 注意这里没有分号：这是块的尾表达式。
        source.get().consume()
    }

    let log = Rc::new(RefCell::new(Vec::new()));
    run(Rc::clone(&log));
    Rc::try_unwrap(log).unwrap().into_inner()
}

// ===========================================================================
// 二、匹配 Ergonomics（Match ergonomics）收紧
// ===========================================================================

/// 2024 迁移时最常见的三种 match ergonomics 报错（下面 `compile_fail` 文档测试会确认它们确实失败）。
///
/// 1) `mut` 不能重置隐式借用绑定模式：
///
/// ```compile_fail
/// let opt = Some(5i32);
/// if let Some(mut x) = &opt {
///     // 2024 报错：
///     // error: cannot mutably bind by value within an implicitly-borrowing pattern
///     x += 1;
/// }
/// ```
///
/// 2) 隐式借用模式里不能显式写 `&` 去解引用：
///
/// ```compile_fail
/// let opt = Some(&5i32);
/// if let Some(&x) = &opt {
///     // 2024 报错：
///     // error: cannot explicitly dereference within an implicitly-borrowing pattern
///     println!("{x}");
/// }
/// ```
///
/// 3) `let ... else` 同样受约束：
///
/// ```compile_fail
/// let opt = Some(5i32);
/// let Some(mut x) = &opt else { return; };
/// // 2024 报错同样是 cannot mutably bind by value within an implicitly-borrowing pattern。
/// println!("{x}");
/// ```
///
/// 正确的 2024 写法见 [`peek_copy`] 与 [`bump`]：要么显式 `as_mut()`，要么拿到 `&T` 后再复制。
pub fn match_ergonomics_doc_anchor() {}

/// 只读访问 `&Option<i32>`：绑定得到的 `x` 已经是 `&i32`，需要值时显式解引用。
pub fn peek_copy(opt: &Option<i32>) -> Option<i32> {
    let Some(x) = opt else {
        return None;
    };
    Some(*x + 1)
}

/// 修改 `&mut Option<i32>` 内部的值：用 `as_mut()` 拿到 `Option<&mut i32>`，
/// 绑定 `x: &mut i32` 后直接 `*x += 1`，不写 `mut x`。
pub fn bump(opt: &mut Option<i32>) -> Option<i32> {
    let x = opt.as_mut()?;
    *x += 1;
    Some(*x)
}

/// 在 `&[i32]` 里找第一个偶数：返回 `Option<&i32>`，全程不复制切片。
pub fn first_even_ref(values: &[i32]) -> Option<&i32> {
    values.iter().find(|value| **value % 2 == 0)
}

// ===========================================================================
// 三、RPIT（返回位置 impl Trait）的捕获规则
// ===========================================================================

/// 2024 的 `impl Iterator` 默认会捕获函数签名里出现的**全部**生命周期参数（包括 `values`）。
///
/// 也就是说，如果不写 `+ use<>`，返回的迭代器类型在编译器看来“借用了 `values`”，
/// 即使函数体只取了 `values.len()` 这个 `usize`。
///
/// 下面的 `compile_fail` 文档测试展示了不写 `use<>` 时的典型后果：
///
/// ```compile_fail,E0502
/// fn indices(values: &[i32]) -> impl Iterator<Item = usize> {
///     0..values.len()
/// }
///
/// let mut data = vec![1, 2, 3];
/// let iter = indices(&data);
/// data.push(4); // 2024：E0502，`data` 仍被 iter 不可变借用
/// let _ = iter.count();
/// ```
///
/// 加上 `+ use<>` 表示“不捕获任何泛型参数/生命周期”，`iter` 不再借用 `data`，
/// 之后立刻 `data.push(4)` 是合法的。
pub fn indices(values: &[i32]) -> impl Iterator<Item = usize> + use<> {
    0..values.len()
}

/// 反过来，如果返回类型确实借用了参数，就用 `+ use<'a>` 精确写出来
/// （`use<'a>` 也可以省略，因为默认捕获在 2024 里就是全部捕获；
/// 显式写出来便于读代码的人知道这里故意借用了参数）。
pub fn squares_up_to<'a>(values: &'a [i32], limit: i32) -> impl Iterator<Item = i32> + use<'a> {
    values
        .iter()
        .copied()
        .filter(move |value| *value <= limit)
        .map(|value| value * value)
}

// ===========================================================================
// 四、`unsafe` 相关迁移
// ===========================================================================

/// 2024 的 `unsafe_op_in_unsafe_fn` 默认为 warn（本工程在 `Cargo.toml` 里设为 `deny`）。
///
/// 即便在 `unsafe fn` 体内，解引用裸指针也必须再写 `unsafe { ... }` 并给出 `// SAFETY:`。
/// 这样函数签名上的“调用者要保证什么”与函数体里的“我依赖了什么”不会混成一团。
///
/// # Safety
///
/// - `a` 与 `b` 必须指向有效、对齐、已初始化的 `i32`；
/// - 本函数只读取它们，不允许在调用期间被其他线程修改。
pub unsafe fn add_via_raw(a: *const i32, b: *const i32) -> i32 {
    // SAFETY: 调用者保证两个指针有效、对齐、已初始化，且本函数只读。
    unsafe { *a + *b }
}

/// `static mut` 的启动次数：演示 2024 中如何不创建引用来读写可变静态量。
static mut STARTUP_COUNT: u32 = 0;

/// 通过 `&raw const` 取地址：不创建引用，因此不会触发 `static_mut_refs` 拒绝。
///
/// 注意：在 2024 里 `&raw const COUNTER` 本身是安全操作（不读写内存），
/// 只有真正通过裸指针解引用时才需要 `unsafe`。
pub fn raw_pointer_to_static_mut() -> *const u32 {
    &raw const STARTUP_COUNT
}

/// 演示 `&raw mut` + 解引用。真实项目优先用 `AtomicU32`，这里只是为了展示语法。
///
/// 函数内局部 `static mut` 只有本函数能访问，测试里单线程调用，所以不会并发竞争。
pub fn increment_local_static() -> u32 {
    static mut LOCAL: u32 = 0;
    // SAFETY: LOCAL 仅在本函数内可见，且演示代码只在单线程测试里调用；
    // 这里没有同时存活的引用，只有先取裸指针再解引用。
    unsafe {
        let ptr = &raw mut LOCAL;
        *ptr += 1;
        *ptr
    }
}

/// 下面这个 `compile_fail` 说明：就算已经进了 `unsafe` 块，
/// 对 `static mut` 创建引用在 2024 里仍然被 `static_mut_refs` 拒绝（deny by default）：
///
/// ```compile_fail
/// static mut COUNTER: u32 = 0;
/// unsafe {
///     let r = &COUNTER; // error: creating a shared reference to mutable static
///     println!("{r}");
/// }
/// ```
///
/// 而 `unsafe extern` 块是 2024 的硬性要求：
///
/// ```compile_fail
/// extern "C" {
///     fn abs(input: i32) -> i32;
/// }
/// // 2024 报错：error: extern blocks must be unsafe
/// ```
///
/// 正确写法：
///
/// ```
/// unsafe extern "C" {
///     fn abs(input: i32) -> i32;
/// }
/// // SAFETY: 标准 C 库的 abs 接受 i32、返回 i32，无指针参数，不会失败。
/// let value = unsafe { abs(-7) };
/// assert_eq!(value, 7);
/// ```
pub fn ffi_doc_anchor() {}

// ===========================================================================
// 五、保留字 `gen` 与 `if let` 链
// ===========================================================================

/// 2024 把 `gen` 保留给未来的生成器语法（`gen` 块尚未稳定，但名字先占住）。
///
/// 旧代码里的变量 `gen` 需要写成 `r#gen` 或改名；`async` 等也同理可写原始标识符。
pub fn raw_identifier_demo() -> u32 {
    let r#gen = 7u32;
    r#gen * 6
}

/// `if let` 链：Rust 1.88 稳定，但**只在 2024 Edition 可用**。
///
/// 多个 `let` 模式可以用 `&&` 串起来，从左到右短路；比嵌套 `if let` 少两层缩进。
pub fn let_chains_login(user: Option<&str>, password: Option<&str>) -> bool {
    if let Some(user) = user
        && !user.is_empty()
        && let Some(password) = password
        && password.len() >= 4
    {
        true
    } else {
        false
    }
}

/// 运行入口：把本模块所有可观察结论打印出来。
pub fn demo() {
    println!("-- if let 未匹配：临时值先 drop，再进入 else");
    println!("   {:?}", if_let_temporaries_not_matched());
    println!("-- if let 匹配成功：临时值活到 then 末尾");
    println!("   {:?}", if_let_temporaries_matched());
    println!("-- 块尾表达式临时值先于局部变量释放");
    println!("   {:?}", tail_expression_temporary_drops_first());

    println!(
        "-- 匹配 Ergonomics：peek_copy(Some(41)) = {:?}",
        peek_copy(&Some(41))
    );
    let mut slot = Some(9);
    println!(
        "-- bump(&mut Some(9)) = {:?}，之后 slot = {:?}",
        bump(&mut slot),
        slot
    );
    println!(
        "-- first_even_ref(&[1,3,4,6]) = {:?}",
        first_even_ref(&[1, 3, 4, 6])
    );

    let data = vec![10, 20, 30];
    let count = indices(&data).count();
    println!("-- indices(&[10,20,30]).count() = {count}（+ use<> 不借用 data）");
    println!(
        "-- squares_up_to(&[1,2,3,4], 3) = {:?}",
        squares_up_to(&[1, 2, 3, 4], 3).collect::<Vec<_>>()
    );

    let a = 20;
    let b = 22;
    // SAFETY: a、b 是栈上有效且对齐的 i32，调用期间不会移动或修改。
    let sum = unsafe { add_via_raw(&raw const a, &raw const b) };
    println!("-- add_via_raw(&20, &22) = {sum}");

    println!("-- r#gen * 6 = {}", raw_identifier_demo());
    println!("-- increment_local_static() = {}", increment_local_static());
    println!(
        "-- let_chains_login = {}",
        let_chains_login(Some("ada"), Some("rust"))
    );
    println!(
        "-- raw pointer to static mut = {:p}",
        raw_pointer_to_static_mut()
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn if_let_temporary_is_dropped_before_else() {
        assert_eq!(if_let_temporaries_not_matched(), ["scrutinee_temp", "else"]);
    }

    #[test]
    fn if_let_matched_temporary_lives_until_then_end() {
        assert_eq!(
            if_let_temporaries_matched(),
            ["then", "then_end", "scrutinee_temp"]
        );
    }

    #[test]
    fn tail_expression_temporary_drops_before_local() {
        assert_eq!(
            tail_expression_temporary_drops_first(),
            ["tail_temp", "local"]
        );
    }

    #[test]
    fn match_ergonomics_fixed_versions_work() {
        assert_eq!(peek_copy(&Some(41)), Some(42));
        assert_eq!(peek_copy(&None), None);

        let mut slot = Some(9);
        assert_eq!(bump(&mut slot), Some(10));
        assert_eq!(slot, Some(10));
        assert_eq!(bump(&mut None), None);

        assert_eq!(first_even_ref(&[1, 3, 4, 6]), Some(&4));
        assert_eq!(first_even_ref(&[1, 3, 5]), None);
    }

    #[test]
    fn rpit_use_empty_does_not_borrow_input() {
        let mut data = vec![1, 2, 3];
        let count = indices(&data).count();
        // 如果 indices 没写 `+ use<>`，下一行在 2024 下会 E0502。
        data.push(4);
        assert_eq!(count, 3);
        assert_eq!(data, [1, 2, 3, 4]);

        let squares: Vec<i32> = squares_up_to(&[1, 2, 3, 4], 2).collect();
        assert_eq!(squares, [1, 4]);
    }

    #[test]
    fn unsafe_fn_body_uses_inner_unsafe_block() {
        let (a, b) = (20i32, 22i32);
        // SAFETY: 两个指针来自仍然存活的栈变量，对齐且已初始化，调用期间不变。
        let sum = unsafe { add_via_raw(&raw const a, &raw const b) };
        assert_eq!(sum, 42);
    }

    #[test]
    fn static_mut_is_accessed_via_raw_pointers() {
        let ptr = raw_pointer_to_static_mut();
        assert!(!ptr.is_null());
        // 注意：不比较指针值是否“递增”，只验证取地址与递增路径可用。
        let first = increment_local_static();
        let second = increment_local_static();
        assert_eq!(second, first + 1);
    }

    #[test]
    fn reserved_keyword_and_let_chains() {
        assert_eq!(raw_identifier_demo(), 42);
        assert!(let_chains_login(Some("ada"), Some("rust")));
        assert!(!let_chains_login(Some(""), Some("rust")));
        assert!(!let_chains_login(Some("ada"), Some("rs")));
        assert!(!let_chains_login(None, Some("rust")));
    }
}
