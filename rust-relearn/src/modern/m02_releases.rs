//! # Modern 02 · Rust 1.85 → 1.100 稳定 API 巡礼
//!
//! 对应阅读：Rust 官方博客的 release 公告（<https://blog.rust-lang.org/>）与
//! 每版 RELEASES.md。本模块把 **1.85 到 1.100** 之间对日常写代码最有用的稳定 API
//! 做成可运行、可断言的例子；每个函数上方都标注了稳定版本。
//!
//! ## 先带走这三件事
//!
//! 1. **版本号可以精确到“这个函数哪一版能用”**：看函数文档右上角的 “since 1.xx” 或
//!    `rust-src` 里的 `#[stable(feature = ..., since = "1.xx.0")]`。
//! 2. **标准库这几年的主线是三件事**：
//!    - 把常见模式收进 std（`extract_if`、`pop_if`、`from_fn`、`assert_matches!`、`pipe`）；
//!    - 把 `unsafe` 收窄成安全 API（`update`、`new_zeroed`、`Box::take`、`DropGuard`、`Allocator`）；
//!    - 补齐数值/字符串的细粒度操作（`strict_*`、位运算、`NumBuffer`、`substr_range`）。
//! 3. **不要背 API，要记“哪类问题现在有 std 解”**：看到手写环形计数、手写 defer、
//!    手写容器分配器、手写 `match { ... else => unreachable!() }`，先来这张表查一下。
//!
//! ## 按版本速查
//!
//! | 版本 | 本模块演示的稳定项 |
//! |------|--------------------|
//! | 1.85 | `Waker::noop()`、async 闭包（见 [`super::m03_async_future`]） |
//! | 1.86 | `slice::get_disjoint_mut`、`HashMap::get_disjoint_mut`、`f32/f64::next_up/next_down`、`Vec::pop_if` |
//! | 1.87 | `Vec::extract_if`、`io::pipe`、`Box::<MaybeUninit<T>>::write` |
//! | 1.88 | `HashMap::extract_if`、`if let` 链（仅 2024） |
//! | 1.89 | `Result::flatten`、`File::lock/try_lock/unlock` |
//! | 1.91 | `BTreeMap::extract_if`、整数 `strict_*` 运算、`Duration::from_mins/from_hours` |
//! | 1.92 | `Box/Rc/Arc::new_zeroed`、`RwLockWriteGuard::downgrade` |
//! | 1.93 | `Vec/String::into_raw_parts`、`std::fmt::from_fn` |
//! | 1.94 | 数组 `array_windows::<N>()`、`LazyLock::get/get_mut/force_mut` 关联函数 |
//! | 1.95 | `Atomic*::update`、`Vec::push_mut/insert_mut`、`MaybeUninit` 数组互转、`cfg_select!` |
//! | 1.96 | `assert_matches!`（需 `use std::assert_matches`） |
//! | 1.97 | 整数 `bit_width/highest_one/lowest_one/isolate_*` |
//! | 1.98 | `NumBuffer` + `format_into`、`str::substr_range`、浮点 `algebraic_*`、`String::from_utf16le/be`、`strip_circumfix` |
//! | 1.99 | `Vec::into_parts/from_parts`、`Box::into_non_null/from_non_null`、`Layout::for_value_raw`、`size_of_val_raw` |
//! | 1.100 | `!` never 类型、`Allocator` + `Vec::new_in/Box::new_in`、`DropGuard`、`conjure_zst`、`Box/Rc/Arc::map`、`Box::take`、`bool::toggle`、`Vec::from_fn` |
//!
//! ## 代码地图
//!
//! 函数按主题排列，每个函数都很短：直接搜函数名即可跳到对应演示；测试在文件末尾，
//! 断言写明了期望值，方便你改输入后立刻看到差异。
//!
//! ## 常见坑
//!
//! - `HashMap::get_disjoint_mut` 返回的是 `[Option<&mut V>; N]`（键可能不存在），
//!   而 `slice::get_disjoint_mut` 返回 `Result<[&mut T; N], _>`（越界/重叠才失败）。
//! - `Box::new_zeroed()` 返回的是 `Box<MaybeUninit<T>>`，**不是** `Box<T>`；
//!   必须 `write` 或确认零值合法后 `assume_init`，否则编译器不会让你当 `T` 用。
//! - `LazyLock::get/get_mut/force_mut` 是**关联函数**（`LazyLock::get(&lazy)`），
//!   不是方法；`get` 不会触发初始化，只有 `Deref`/`force` 才会。
//! - `assert_matches!` 不在 prelude 里，要 `use std::assert_matches;`（导入的是宏本身）。
//!
//! ## 运行
//!
//! ```text
//! cargo run --bin tour -- modern 02
//! cargo test modern::m02_releases
//! ```

use std::alloc::{AllocError, Allocator, Global, Layout};
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap};
use std::fmt::NumBuffer;
use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::mem::{self, DropGuard, MaybeUninit};
use std::ptr::NonNull;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, LazyLock, RwLock, RwLockWriteGuard};
use std::time::Duration;

// ===========================================================================
// 1.86：get_disjoint_mut、next_up/next_down、Vec::pop_if
// ===========================================================================

/// 1.86：`slice::get_disjoint_mut` 一次拿到**多个不重叠**的 `&mut T`。
///
/// 过去要拆两次切片或 `split_at_mut`；现在传下标数组，越界或重复下标会返回 `Err`。
pub fn slice_get_disjoint_mut_demo() -> [i32; 2] {
    let mut data = [1, 2, 3, 4];
    let [first, third] = data.get_disjoint_mut([0, 2]).expect("0 和 2 合法且不重叠");
    *first += 10;
    *third += 30;
    [*first, *third]
}

/// 1.86：`HashMap::get_disjoint_mut` 一次可变借用多个键。
///
/// 返回 `[Option<&mut V>; N]`：每个键对应一个 `Option`，键不存在就是 `None`。
pub fn hashmap_get_disjoint_mut_demo() -> (i32, i32) {
    let mut scores = HashMap::from([("ada", 1), ("bob", 2), ("cyd", 3)]);
    let [ada, bob, missing] = scores.get_disjoint_mut([&"ada", &"bob", &"nobody"]);
    let ada = ada.expect("ada 存在");
    *ada += 10;
    let bob = bob.expect("bob 存在");
    *bob += 20;
    assert!(missing.is_none());
    (*ada, *bob)
}

/// 1.86：`f32::next_up` / `next_down` 取相邻可表示浮点数。
///
/// 过去要手写 `f32::from_bits(x.to_bits() + 1)` 还要处理 `-0.0`、无穷、NaN 边界，
/// 现在标准库直接给出正确结果。
pub fn next_up_next_down_demo() -> (f32, f32) {
    let x = 1.0f32;
    (x.next_up(), x.next_down())
}

/// 1.86：`Vec::pop_if` 只在栈顶元素满足条件时才弹出。
pub fn vec_pop_if_demo() -> (Option<i32>, Option<i32>, Vec<i32>) {
    let mut v = vec![1, 2, 3];
    let popped = v.pop_if(|top| *top == 3);
    let not_popped = v.pop_if(|top| *top == 99);
    (popped, not_popped, v)
}

// ===========================================================================
// 1.87：Vec::extract_if、io::pipe、Box<MaybeUninit<T>>::write
// ===========================================================================

/// 1.87：`Vec::extract_if(range, predicate)` 把满足条件的元素**移出**并返回迭代器。
///
/// 和 `drain(..).filter(...)` 的区别：不满足条件的元素留在原 `Vec`，不产生中间拷贝；
/// 迭代器不消费完时，剩余满足条件的元素也不会丢（drop 时保留在原处）。
pub fn vec_extract_if_demo() -> (Vec<i32>, Vec<i32>) {
    let mut v = vec![1, 2, 3, 4, 5, 6];
    let evens: Vec<i32> = v.extract_if(.., |value| *value % 2 == 0).collect();
    (evens, v)
}

/// 1.87：`io::pipe()` 创建匿名管道，返回 `(PipeReader, PipeWriter)`。
///
/// Windows 上也是原生支持，不再需要平台相关代码。
pub fn pipe_roundtrip(message: &str) -> io::Result<String> {
    let (mut reader, mut writer) = io::pipe()?;
    writer.write_all(message.as_bytes())?;
    // 写端不关闭，读端的 read_to_string 就等不到 EOF，会一直阻塞。
    drop(writer);
    let mut received = String::new();
    reader.read_to_string(&mut received)?;
    Ok(received)
}

/// 1.87：`Box::<MaybeUninit<T>>::write(value)` 把值写进未初始化的堆内存并返回 `Box<T>`。
///
/// 适合“先分配大块内存、稍后再填充”的场景，比先 `Box::new(Default)` 再覆盖少一次初始化。
pub fn box_uninit_write_demo() -> Box<[u32; 4]> {
    let uninit: Box<MaybeUninit<[u32; 4]>> = Box::new_uninit();
    let initialized: Box<[u32; 4]> = Box::write(uninit, [1, 2, 3, 4]);
    initialized
}

// ===========================================================================
// 1.88：HashMap::extract_if（以及 2024 的 if let 链，见 m01）
// ===========================================================================

/// `HashMap::extract_if` 演示用的 `(键, 值)` 列表（别名让签名更好读）。
type IntPairs = Vec<(i32, i32)>;

/// 1.88：`HashMap::extract_if(predicate)` 按 `(K, V)` 移除元素并产出 `(K, V)`。
pub fn hashmap_extract_if_demo() -> (IntPairs, IntPairs) {
    let mut map = HashMap::from([(1, 10), (2, 20), (3, 30), (4, 40)]);
    let mut removed: IntPairs = map.extract_if(|key, _| key % 2 == 0).collect();
    removed.sort_unstable();
    let mut kept: IntPairs = map.into_iter().collect();
    kept.sort_unstable();
    (removed, kept)
}

// ===========================================================================
// 1.89：Result::flatten、File 锁
// ===========================================================================

/// `Result::flatten` 演示用的统一结果类型。
type FlattenedResult = Result<i32, &'static str>;

/// 1.89：`Result::flatten` 把 `Result<Result<T, E>, E>` 压平成 `Result<T, E>`。
///
/// 两层是同一个错误类型 `E` 时可用；若内外错误类型不同，先 `map_err` 统一。
pub fn result_flatten_demo() -> (FlattenedResult, FlattenedResult, FlattenedResult) {
    let ok_ok: Result<Result<i32, &str>, &str> = Ok(Ok(7));
    let ok_err: Result<Result<i32, &str>, &str> = Ok(Err("内层错误"));
    let err_outer: Result<Result<i32, &str>, &str> = Err("外层错误");
    (ok_ok.flatten(), ok_err.flatten(), err_outer.flatten())
}

/// 1.89：`File::try_lock` / `unlock` 提供跨进程文件锁（`lock`/`lock_shared` 是阻塞版）。
///
/// 这里用临时目录里按进程号命名的文件演示“加锁成功再解锁”，结束前删除临时文件。
pub fn file_try_lock_roundtrip() -> io::Result<bool> {
    let path = std::env::temp_dir().join(format!("rust-relearn-lock-{}.tmp", std::process::id()));
    let mut file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(true)
        .open(&path)?;
    file.write_all(b"lock me")?;

    let locked = match file.try_lock() {
        Ok(()) => true,
        // 锁被其他进程/句柄占用，或者平台不支持：演示中统一视为“没拿到锁”。
        Err(_) => false,
    };
    let unlocked = locked && file.unlock().is_ok();
    drop(file);
    let _ = fs::remove_file(&path);
    Ok(locked && unlocked)
}

// ===========================================================================
// 1.91：BTreeMap::extract_if、strict_* 运算、Duration::from_mins/from_hours
// ===========================================================================

/// `BTreeMap::extract_if` 演示用的 `(键, 名字)` 列表。
type NamedEntries = Vec<(i32, &'static str)>;

/// 1.91：`BTreeMap::extract_if(range, predicate)`，与 `HashMap` 版对应，但按有序区间遍历。
pub fn btreemap_extract_if_demo() -> (NamedEntries, NamedEntries) {
    let mut map = BTreeMap::from([(1, "one"), (2, "two"), (3, "three"), (4, "four")]);
    let removed: NamedEntries = map.extract_if(.., |key, _| *key > 2).collect();
    let kept: NamedEntries = map.into_iter().collect();
    (removed, kept)
}

/// 1.91：`strict_add` 在溢出时**必定 panic**。
///
/// `+` 在 debug 下 panic、release 下回绕（wrapping）；`strict_*` 在任何 profile 下
/// 都拒绝溢出，适合“溢出就是程序 bug”的计数/下标计算。需要检测而不是 panic 时用 `checked_*`。
pub fn strict_add_demo(a: u8, b: u8) -> u8 {
    a.strict_add(b)
}

/// 1.91：`Duration::from_mins` / `from_hours` 省去 `from_secs(120)` 这种心算。
pub fn duration_constructors_demo() -> (Duration, Duration) {
    (Duration::from_mins(2), Duration::from_hours(1))
}

// ===========================================================================
// 1.92：Box/Rc/Arc::new_zeroed、RwLockWriteGuard::downgrade
// ===========================================================================

/// 1.92：`Box::new_zeroed`、`Rc::new_zeroed`、`Arc::new_zeroed`。
///
/// 返回的是装了 `MaybeUninit<T>` 的智能指针，内存已清零但**类型上仍视为未初始化**。
/// 对“全零即合法”的类型（整数、`u8`、数组等）可以直接 `assume_init`。
pub fn new_zeroed_demo() -> (u32, u8, u8) {
    let mut boxed: Box<MaybeUninit<u32>> = Box::new_zeroed();
    boxed.write(0xDEAD_BEEF);
    // SAFETY: 上一行刚写入 u32，Box 的堆内存已初始化为合法 u32。
    let boxed: Box<u32> = unsafe { boxed.assume_init() };

    let rc: Rc<MaybeUninit<u8>> = Rc::new_zeroed();
    // SAFETY: new_zeroed 把内存清零，而 u8 的所有位模式都是合法值。
    let rc: Rc<u8> = unsafe { rc.assume_init() };

    let arc: Arc<MaybeUninit<u8>> = Arc::new_zeroed();
    // SAFETY: 同上。
    let arc: Arc<u8> = unsafe { arc.assume_init() };

    (*boxed, *rc, *arc)
}

/// 1.92：`RwLockWriteGuard::downgrade(guard)` 把写锁**原子地**降级为读锁（不释放再重抢）。
///
/// 它是关联函数而不是方法：`RwLockWriteGuard::downgrade(write_guard)`。
pub fn rwlock_downgrade_demo() -> Vec<i32> {
    let lock = RwLock::new(vec![1, 2]);
    let mut write_guard = lock.write().expect("新建的锁不会 poison");
    write_guard.push(3);
    let read_guard = RwLockWriteGuard::downgrade(write_guard);
    let snapshot = read_guard.clone();
    drop(read_guard);
    snapshot
}

// ===========================================================================
// 1.93：Vec/String::into_raw_parts、std::fmt::from_fn
// ===========================================================================

/// 1.93：`Vec::into_raw_parts` / `String::into_raw_parts` 是 `from_raw_parts` 的逆操作。
///
/// 过去要依次 `as_mut_ptr()` + `mem::forget()` + 记下 len/cap；现在一步拆成三元组。
pub fn raw_parts_roundtrip() -> (String, Vec<u8>) {
    let values = vec![1u8, 2, 3];
    let (ptr, len, cap) = values.into_raw_parts();
    // SAFETY: ptr/len/cap 刚刚来自一个由 Global 分配、处于有效状态的 Vec<u8>，只重建一次。
    let rebuilt_values = unsafe { Vec::from_raw_parts(ptr, len, cap) };

    let text = String::from("rust");
    let (ptr, len, cap) = text.into_raw_parts();
    // SAFETY: 同上；字符串内容是合法的 UTF-8，且只重建一次。
    let rebuilt_text = unsafe { String::from_raw_parts(ptr, len, cap) };
    (rebuilt_text, rebuilt_values)
}

/// 1.93：`std::fmt::from_fn` 用闭包快速构造一个 `Display`/`Debug` 适配器。
///
/// 适合在 `format!` 里临时拼一段“不想专门定义 struct 实现 Display”的输出。
pub fn fmt_from_fn_demo() -> String {
    format!("{}", std::fmt::from_fn(|f| write!(f, "{}-{}", 1, 2)))
}

// ===========================================================================
// 1.94：array_windows、LazyLock 关联函数
// ===========================================================================

/// 1.94：数组的 `array_windows::<N>()` 返回长度为 `N` 的定长滑动窗口 `&[T; N]`。
///
/// 相比 `slice::windows`（返回 `&[T]`），窗口长度进类型，`N` 在编译期确定。
pub fn array_windows_demo() -> Vec<[i32; 2]> {
    let data = [1, 2, 3, 4];
    data.array_windows::<2>().copied().collect()
}

/// 1.94：`LazyLock::get` / `get_mut` / `force_mut` 是关联函数，不是方法。
///
/// - `get(&LazyLock)`：只查询，**不触发**初始化；
/// - `force` / `Deref`：触发初始化并拿到 `&T`；
/// - `get_mut` / `force_mut`：需要 `&mut LazyLock`（通常配合 `static mut` 不现实，多用于局部变量）。
pub fn lazylock_assoc_demo() -> (Option<u32>, u32, Option<u32>, u32) {
    static CONFIG: LazyLock<u32> = LazyLock::new(|| 21 * 2);

    let before = LazyLock::get(&CONFIG).copied();
    let forced = *LazyLock::force(&CONFIG);
    let after = LazyLock::get(&CONFIG).copied();

    let mut local = LazyLock::new(|| 7u32);
    *LazyLock::force_mut(&mut local) += 1;
    let local_value = LazyLock::get_mut(&mut local).copied().unwrap_or(0);
    (before, forced, after, local_value)
}

// ===========================================================================
// 1.95：Atomic*::update、Vec::push_mut/insert_mut、MaybeUninit 数组互转、cfg_select!
// ===========================================================================

/// 1.95：`AtomicBool::update` 用闭包做 CAS 循环，返回**更新前**的旧值。
///
/// 等价于 `fetch_update(.., |v| Some(f(v)))`，但闭包不需要返回 `Option`（不会失败）。
pub fn atomic_update_demo() -> (bool, bool, bool) {
    let flag = AtomicBool::new(false);
    let old_first = flag.update(Ordering::SeqCst, Ordering::SeqCst, |value| !value);
    let after_first = flag.load(Ordering::SeqCst);
    let old_second = flag.update(Ordering::SeqCst, Ordering::SeqCst, |value| value);
    (old_first, after_first, old_second)
}

/// 1.95：`Vec::push_mut` / `insert_mut` 返回指向新插入元素的 `&mut T`。
///
/// 省掉“先 push 再 `last_mut().unwrap()`”，插入后可以立刻初始化/修改，且借用检查器
/// 知道返回引用只和这一次插入绑定。
pub fn vec_push_mut_insert_mut_demo() -> Vec<i32> {
    let mut values = vec![1, 3];
    let pushed = values.push_mut(4);
    *pushed += 10;
    let inserted = values.insert_mut(1, 2);
    *inserted *= 10;
    values
}

/// 1.95：`[MaybeUninit<T>; N]` 与 `MaybeUninit<[T; N]>` 可以互转（`From`/`Into` 双向）。
///
/// 这让“逐槽位初始化数组”和“整块未初始化缓冲区”两种写法能自由切换。
pub fn maybe_uninit_array_conversions_demo() -> ([u8; 2], [u8; 2]) {
    // 方向一：每个元素都已初始化 -> 整个数组可以 assume_init。
    let wrapped: MaybeUninit<[u8; 2]> = [MaybeUninit::new(3u8), MaybeUninit::new(4u8)].into();
    // SAFETY: 两个槽位都通过 MaybeUninit::new 写入，数组整体已初始化。
    let first: [u8; 2] = unsafe { wrapped.assume_init() };

    // 方向二：整个数组已初始化 -> 拆成逐槽位的 MaybeUninit 数组。
    let whole: MaybeUninit<[u8; 2]> = MaybeUninit::new([5u8, 6u8]);
    let pieces: [MaybeUninit<u8>; 2] = whole.into();
    // SAFETY: pieces 来自上面已完全初始化的 [u8; 2]，每个槽位都有效。
    let second: [u8; 2] = pieces.map(|piece| unsafe { piece.assume_init() });
    (first, second)
}

/// 1.95：`cfg_select!` 像按 `cfg` 选择分支的 `match`，替代层层 `#[cfg]` 属性。
///
/// 它常用于“不同平台常量不同”的表达式位置；条件不满足时会尝试后面的分支。
pub fn cfg_select_demo() -> &'static str {
    cfg_select! {
        windows => "windows",
        unix => "unix",
        _ => "other"
    }
}

// ===========================================================================
// 1.96：assert_matches!
// ===========================================================================

/// 1.96：`assert_matches!` 支持模式 + 可选守卫，失败时打印实际值。
///
/// 注意它**不在 prelude**：要 `use std::assert_matches;` 把宏导入作用域。
pub fn assert_matches_demo() -> &'static str {
    use std::assert_matches;

    let result: Result<u32, &str> = Ok(7);
    assert_matches!(result, Ok(7));
    assert_matches!(Some("rust"), Some(name) if name.starts_with('r'));
    assert_matches!(std::iter::empty::<u8>().next(), None);
    "全部模式匹配成功"
}

// ===========================================================================
// 1.97：整数位操作
// ===========================================================================

/// 1.97：整数位操作四件套（还有 `isolate_highest_one` / `isolate_lowest_one`）。
///
/// 以 `40u32 = 0b0010_1000` 为例：
/// - `bit_width` = 6（去掉前导零后的位数）
/// - `highest_one` = `Some(5)`（最高位 1 的**下标**，从 0 开始数）
/// - `lowest_one` = `Some(3)`（最低位 1 的下标）
/// - `isolate_highest_one` = 32、`isolate_lowest_one` = 8（把该位单独留下、其余清零的**权值**）
///
/// 对 `0`：`bit_width` 与 `isolate_*` 返回 `0`，`highest_one` / `lowest_one` 返回 `None`，都不会 panic。
pub fn integer_bit_ops_demo() -> (u32, Option<u32>, Option<u32>, u32, u32) {
    let x = 40u32; // 0b0010_1000
    (
        x.bit_width(),
        x.highest_one(),
        x.lowest_one(),
        x.isolate_highest_one(),
        x.isolate_lowest_one(),
    )
}

// ===========================================================================
// 1.98：NumBuffer、substr_range、algebraic_*、from_utf16le/be、strip_circumfix
// ===========================================================================

/// 1.98：`core::fmt::NumBuffer<T>` + 整数 `format_into`：把整数格式化到栈上小缓冲区，
/// 不经过 `fmt::Display` 的动态分发，也不需要 `String` 分配。
///
/// 返回的 `&str` 借用自 `NumBuffer`，在缓冲区被覆盖或 drop 前有效。
pub fn num_buffer_demo() -> (String, String) {
    let mut buf = NumBuffer::new();
    let unsigned = 1972u32.format_into(&mut buf).to_owned();
    let mut buf = NumBuffer::new();
    let signed = (-1972i32).format_into(&mut buf).to_owned();
    (unsigned, signed)
}

/// 1.98：`str::substr_range(substr)` 返回 `substr` 指向 `self` 的哪个字节区间（`Range<usize>`）。
///
/// **它不是搜索**：std 文档明确说明它用指针算术判断 `substr` 是否是从 `self` 借出来的
/// 子切片，并不调用 `find`。所以 `"a, b".substr_range("b")` 返回 `None`——
/// 字面量 `"b"` 是另一块静态内存，不指向 `"a, b"` 内部。
///
/// 正确用法是配合 `split` / `split_once` 等“本来就从 `self` 借出切片”的 API，
/// 把切片还原成它在原字符串中的字节下标（可直接拿去切片或记录位置）。
pub fn substr_range_demo() -> Vec<(usize, usize)> {
    let data = "a, b, b, a";
    data.split(", ")
        .map(|piece| {
            let range = data
                .substr_range(piece)
                .expect("piece 是从 data 借出的子切片");
            (range.start, range.end)
        })
        .collect()
}

/// 对照：如果只是想“查找子串首次出现的位置”，应该用 `find`（返回起始字节）。
pub fn find_vs_substr_range_demo() -> (Option<usize>, Option<usize>) {
    let data = "a, b, b, a";
    (
        data.find("b"),
        data.substr_range("b").map(|range| range.start),
    )
}

/// 1.98：浮点 `algebraic_add` / `algebraic_sub` / `algebraic_mul` / `algebraic_div`。
///
/// 语义是“允许编译器按代数规则优化”（例如重排、合并），没有普通 `+` 那样严格的
/// 舍入顺序约束；只有在你明确能接受这种放松时才用。默认还是写 `+`。
/// 常规输入下结果通常与 `+` 相同，这里断言两者一致。
pub fn algebraic_float_demo() -> (f64, f64) {
    let sum = 0.1f64.algebraic_add(0.2);
    let standard = 0.1f64 + 0.2;
    (sum, standard)
}

/// 1.98：`String::from_utf16le` / `String::from_utf16be` 从指定字节序的 UTF-16 字节构造字符串。
///
/// 还提供 `from_utf16le_lossy` / `from_utf16be_lossy` 在遇到非法代理项时替换为 U+FFFD。
pub fn utf16_constructors_demo() -> (String, String) {
    // "rs" 的 UTF-16LE 字节：'r'=0x0072 -> [0x72, 0x00]，'s'=0x0073 -> [0x73, 0x00]
    let little = String::from_utf16le(&[0x72, 0x00, 0x73, 0x00]).expect("合法 UTF-16LE");
    // 同样的 "rs" 按大端排列
    let big = String::from_utf16be(&[0x00, 0x72, 0x00, 0x73]).expect("合法 UTF-16BE");
    (little, big)
}

/// 1.98：`strip_circumfix(prefix, suffix)` 同时去掉前后缀（两边都必须匹配才返回 `Some`）。
///
/// 等价于 `strip_prefix(prefix)?.strip_suffix(suffix)`，但只做一次调用。
pub fn strip_circumfix_demo() -> (Option<&'static str>, Option<&'static str>) {
    (
        "**bold**".strip_circumfix("**", "**"),
        "**bold".strip_circumfix("**", "**"),
    )
}

// ===========================================================================
// 1.99：Vec::into_parts/from_parts、Box::into_non_null/from_non_null、Layout::for_value_raw
// ===========================================================================

/// 1.99：`Vec::into_parts` 与 `Vec::from_parts` 用 `NonNull<T>` 代替裸指针拆装 `Vec`。
///
/// 与 `into_raw_parts` 相比多了非空保证（`Vec` 的指针永远非空，哪怕容量为 0）。
pub fn vec_parts_roundtrip() -> Vec<i32> {
    let values = vec![10, 20, 30];
    let (ptr, len, cap) = values.into_parts();
    // SAFETY: 三元组刚由 values.into_parts() 产生，分配器是 Global，且只重建一次。
    unsafe { Vec::from_parts(ptr, len, cap) }
}

/// 1.99：`Box::into_non_null` 与 `Box::from_non_null` 在 `Box<T>` 与 `NonNull<T>` 间转换。
pub fn box_non_null_roundtrip() -> u32 {
    let ptr: NonNull<u32> = Box::into_non_null(Box::new(41u32));
    // SAFETY: ptr 来自 Box::into_non_null，指向有效且已初始化的堆分配，且只重建一次 Box。
    let boxed: Box<u32> = unsafe { Box::from_non_null(ptr) };
    *boxed + 1
}

/// 1.99：`Layout::for_value_raw` 与 `mem::size_of_val_raw` 接受裸指针。
///
/// 过去 `Layout::for_value(&*ptr)` 需要先构造引用，对可能未初始化/dangling 的指针
/// 就产生了“引用必须有效”的额外约束；`*_raw` 版本避开了这一点。
pub fn layout_for_raw_pointer_demo() -> (usize, usize, usize) {
    let value = 42u64;
    let ptr: *const u64 = &raw const value;
    // SAFETY: ptr 指向一个有效、对齐、已初始化的 u64，且指向类型是 Sized（无元数据问题）。
    let layout = unsafe { Layout::for_value_raw(ptr) };
    // SAFETY: 同上，ptr 指向有效的 u64。
    let size = unsafe { mem::size_of_val_raw(ptr) };
    (layout.size(), layout.align(), size)
}

// ===========================================================================
// 1.100：never 类型、Allocator、DropGuard、conjure_zst、智能指针 map、
//        Box::take、bool::toggle、Vec::from_fn
// ===========================================================================

/// 永不放回的函数：返回类型 `!`（never 类型）。1.100 起 `!` 可在稳定版直接书写。
fn never_returns() -> ! {
    panic!("这个函数永远不会正常返回")
}

/// 1.100：`!` never 类型进入稳定版。
///
/// `!` 表示“没有值”，可以强制转换为任意类型。典型用途：
/// - 发散表达式：`panic!`、`loop {}`、`std::process::exit`；
/// - 泛型参数：`Result<T, !>` 表示“错误分支不可能出现”（如某些解析器的内部类型）；
/// - `match` 分支里 `Err(never) => never` 直接类型统一，不用 `unreachable!()`。
pub fn never_type_demo() -> u32 {
    let value: Result<u32, !> = Ok(7);
    let extracted = match value {
        Ok(number) => number,
        Err(never) => never,
    };
    // 让 dead_code 之外的路径也用到 never_returns：只在条件成立时才会执行。
    if extracted == u32::MAX {
        never_returns();
    }
    extracted
}

/// 分配统计器：配合 [`CountingAlloc`] 观察容器真实的内存行为。
#[derive(Debug, Default)]
pub struct AllocCounters {
    /// `allocate` 被调用的次数。
    pub allocations: AtomicUsize,
    /// `deallocate` 被调用的次数。
    pub deallocations: AtomicUsize,
    /// 当前仍由本分配器持有的字节数。
    pub bytes_in_use: AtomicU64,
}

/// 1.100：`std::alloc::Allocator` 稳定后，`Vec<T, A>` / `Box<T, A>` 可以指定分配器。
///
/// 这是一个只做统计的薄包装：每个操作都转发给系统全局分配器 [`Global`]。
/// 真正需要自定义分配器的场景：arena、嵌入式固定内存池、按 NUMA 节点分配、
/// 共享内存等。绝大多数业务代码继续用默认 `Global` 就好。
#[derive(Clone, Debug)]
pub struct CountingAlloc {
    counters: Arc<AllocCounters>,
}

impl CountingAlloc {
    /// 用共享计数器创建一个分配器实例（克隆出的实例共享同一份统计）。
    pub fn new(counters: Arc<AllocCounters>) -> Self {
        Self { counters }
    }
}

// SAFETY: 所有内存操作都原样委托给 `Global`，本类型只额外做原子计数，
// 不改变返回指针的有效性、对齐、大小与释放约定。
unsafe impl Allocator for CountingAlloc {
    fn allocate(&self, layout: Layout) -> Result<NonNull<[u8]>, AllocError> {
        let block = Global.allocate(layout)?;
        self.counters.allocations.fetch_add(1, Ordering::Relaxed);
        self.counters
            .bytes_in_use
            .fetch_add(layout.size() as u64, Ordering::Relaxed);
        Ok(block)
    }

    unsafe fn deallocate(&self, ptr: NonNull<u8>, layout: Layout) {
        self.counters.deallocations.fetch_add(1, Ordering::Relaxed);
        self.counters
            .bytes_in_use
            .fetch_sub(layout.size() as u64, Ordering::Relaxed);
        // SAFETY: 调用者按 Allocator::deallocate 的契约保证 ptr/layout 来自同一次分配；
        // 本分配器的分配都委托给了 Global，所以这里也交还给 Global。
        unsafe { Global.deallocate(ptr, layout) }
    }
}

/// 1.100：在 `Vec::new_in` / `Box::new_in` 中使用自定义分配器。
///
/// 返回值 `(存活期间分配次数, 全部释放后的分配次数, 存活期间占用字节数)`，
/// 测试里还会确认全部释放后 `bytes_in_use == 0`。
pub fn counting_allocator_demo() -> (usize, usize, u64) {
    let counters = Arc::new(AllocCounters::default());

    let mut values: Vec<u32, CountingAlloc> =
        Vec::new_in(CountingAlloc::new(Arc::clone(&counters)));
    values.extend(1..=64);
    let boxed: Box<u32, CountingAlloc> =
        Box::new_in(100, CountingAlloc::new(Arc::clone(&counters)));

    let allocations_while_alive = counters.allocations.load(Ordering::Relaxed);
    let bytes_while_alive = counters.bytes_in_use.load(Ordering::Relaxed);
    let sum: u32 = values.iter().sum::<u32>() + *boxed;
    assert_eq!(sum, 64 * 65 / 2 + 100);

    drop(values);
    drop(boxed);
    let allocations_after_drop = counters.allocations.load(Ordering::Relaxed);
    (
        allocations_while_alive,
        allocations_after_drop,
        bytes_while_alive,
    )
}

/// 1.100：`std::mem::DropGuard` 是标准库自带的“defer/scope guard”。
///
/// `DropGuard::new(value, f)` 持有 `value` 并在 drop 时调用 `f(value)`；
/// `DropGuard::dismiss(guard)` 取消回调并取回 `value`。过去这需要自己写或引第三方 `scopeguard`。
pub fn drop_guard_demo() -> (Vec<String>, String, usize) {
    let log = Rc::new(RefCell::new(Vec::<String>::new()));

    {
        let log_in_guard = Rc::clone(&log);
        let mut guard = DropGuard::new(String::from("temp"), move |value| {
            log_in_guard.borrow_mut().push(format!("drop:{value}"));
        });
        // DropGuard 实现了 Deref/DerefMut，可以直接当 String 用。
        guard.push_str("!!");
        // 离开作用域：guard 被 drop，回调执行，日志记录 "drop:temp!!"。
    }

    let log_in_guard = Rc::clone(&log);
    let guard = DropGuard::new(String::from("keep"), move |value| {
        log_in_guard.borrow_mut().push(format!("drop:{value}"));
    });
    let kept = DropGuard::dismiss(guard); // 不执行回调，取回 "keep"

    let events = Rc::try_unwrap(log).expect("所有 Rc 已释放").into_inner();
    let count = events.len();
    (events, kept, count)
}

/// 一个零大小、无字段、无 `Drop`、无不变量的普通类型，用来演示 `conjure_zst`。
#[derive(Debug, PartialEq, Eq)]
pub struct ZeroToken;

/// 1.100：`std::mem::conjure_zst::<T>()` 凭空构造零大小类型的值。
///
/// 它替代了 `[MaybeUninit::uninit().assume_init()]` 这种伪装写法，但仍然是 `unsafe`：
/// 调用者必须保证 `T` 是零大小、**可构造（inhabited）**，且构造出的值不破坏类型不变量。
/// 不要对“私有字段的令牌类型”使用它——那可能绕过库作者刻意限制的构造条件。
pub fn conjure_zst_demo() -> ([i32; 0], ZeroToken) {
    // SAFETY: [i32; 0] 是零大小、可构造、无 Drop 的内置数组类型。
    let empty: [i32; 0] = unsafe { mem::conjure_zst() };
    // SAFETY: ZeroToken 是无字段单元结构体，零大小且只有一个合法值。
    let token: ZeroToken = unsafe { mem::conjure_zst() };
    (empty, token)
}

/// 1.100：`Box::map` / `Rc::map` / `Arc::map` 在指针内部原地转换值（关联函数形式）。
///
/// 好处是当原来的智能指针是唯一所有者时，不重新分配内存；
/// 并且函数是 `FnOnce(T) -> U`，不需要你先把值搬出来。
pub fn smart_pointer_map_demo() -> (i32, usize, i32) {
    let boxed: Box<i32> = Box::map(Box::new(2), |value| value * 3);
    let rc: Rc<usize> = Rc::map(Rc::new(String::from("rust")), |text| text.len());
    let arc: Arc<i32> = Arc::map(Arc::new(5i32), |value| value + 1);
    (*boxed, *rc, *arc)
}

/// 1.100：`Box::take` 把 `Box<T>` 拆成 `(T, Box<MaybeUninit<T>>)`，复用原来的堆内存。
///
/// 与 `Box::write`（1.87 的关联函数 `Box::<MaybeUninit<T>>::write`）配合，
/// 可以在同一块堆内存上“取出旧值 -> 换入新值”，不额外分配。
pub fn box_take_write_demo() -> u32 {
    let boxed = Box::new(10u32);
    let (value, slot) = Box::take(boxed);
    let boxed = Box::write(slot, value + 32);
    *boxed
}

/// 1.100：`bool::toggle(&mut self)` 把布尔值取反。
pub fn bool_toggle_demo() -> [bool; 2] {
    let mut flag = false;
    flag.toggle();
    let after_first = flag;
    flag.toggle();
    let after_second = flag;
    [after_first, after_second]
}

/// 1.100：`Vec::from_fn(len, f)` 用下标闭包构造 `Vec`；闭包的 `&mut` 状态按顺序调用。
pub fn vec_from_fn_demo() -> Vec<u32> {
    let mut state = 1u32;
    Vec::from_fn(6, |_| {
        let current = state;
        state *= 2;
        current
    })
}

/// 运行入口：挑选每个小主题的代表性结果打印，完整断言在测试里。
pub fn demo() {
    println!(
        "1.86 slice::get_disjoint_mut       -> {:?}",
        slice_get_disjoint_mut_demo()
    );
    println!(
        "1.86 HashMap::get_disjoint_mut     -> {:?}",
        hashmap_get_disjoint_mut_demo()
    );
    println!(
        "1.86 next_up / next_down           -> {:?}",
        next_up_next_down_demo()
    );
    println!(
        "1.86 Vec::pop_if                   -> {:?}",
        vec_pop_if_demo()
    );
    println!(
        "1.87 Vec::extract_if               -> {:?}",
        vec_extract_if_demo()
    );
    println!(
        "1.87 io::pipe                      -> {:?}",
        pipe_roundtrip("hello pipe")
    );
    println!(
        "1.87 Box::write                    -> {:?}",
        box_uninit_write_demo()
    );
    println!(
        "1.88 HashMap::extract_if           -> {:?}",
        hashmap_extract_if_demo()
    );
    println!(
        "1.89 Result::flatten               -> {:?}",
        result_flatten_demo()
    );
    println!(
        "1.89 File::try_lock / unlock       -> {:?}",
        file_try_lock_roundtrip()
    );
    println!(
        "1.91 BTreeMap::extract_if          -> {:?}",
        btreemap_extract_if_demo()
    );
    println!(
        "1.91 strict_add(200, 55)           -> {:?}",
        strict_add_demo(200, 55)
    );
    println!(
        "1.91 Duration::from_mins / hours   -> {:?}",
        duration_constructors_demo()
    );
    println!(
        "1.92 new_zeroed (Box/Rc/Arc)       -> {:?}",
        new_zeroed_demo()
    );
    println!(
        "1.92 RwLockWriteGuard::downgrade   -> {:?}",
        rwlock_downgrade_demo()
    );
    println!(
        "1.93 into_raw_parts roundtrip      -> {:?}",
        raw_parts_roundtrip()
    );
    println!(
        "1.93 std::fmt::from_fn             -> {:?}",
        fmt_from_fn_demo()
    );
    println!(
        "1.94 array_windows                 -> {:?}",
        array_windows_demo()
    );
    println!(
        "1.94 LazyLock 关联函数             -> {:?}",
        lazylock_assoc_demo()
    );
    println!(
        "1.95 AtomicBool::update            -> {:?}",
        atomic_update_demo()
    );
    println!(
        "1.95 push_mut / insert_mut         -> {:?}",
        vec_push_mut_insert_mut_demo()
    );
    println!(
        "1.95 MaybeUninit 数组互转          -> {:?}",
        maybe_uninit_array_conversions_demo()
    );
    println!(
        "1.95 cfg_select!                   -> {:?}",
        cfg_select_demo()
    );
    println!(
        "1.96 assert_matches!               -> {:?}",
        assert_matches_demo()
    );
    println!(
        "1.97 整数位操作 40u32              -> {:?}",
        integer_bit_ops_demo()
    );
    println!(
        "1.98 NumBuffer::format_into        -> {:?}",
        num_buffer_demo()
    );
    println!(
        "1.98 substr_range(split pieces)    -> {:?}",
        substr_range_demo()
    );
    println!(
        "1.98 find(\"b\") vs substr_range(\"b\") -> {:?}",
        find_vs_substr_range_demo()
    );
    println!(
        "1.98 algebraic_add vs +            -> {:?}",
        algebraic_float_demo()
    );
    println!(
        "1.98 from_utf16le / from_utf16be   -> {:?}",
        utf16_constructors_demo()
    );
    println!(
        "1.98 strip_circumfix               -> {:?}",
        strip_circumfix_demo()
    );
    println!(
        "1.99 Vec::into_parts/from_parts    -> {:?}",
        vec_parts_roundtrip()
    );
    println!(
        "1.99 Box::into_non_null            -> {:?}",
        box_non_null_roundtrip()
    );
    println!(
        "1.99 Layout::for_value_raw         -> {:?}",
        layout_for_raw_pointer_demo()
    );
    println!(
        "1.100 never 类型                   -> {:?}",
        never_type_demo()
    );
    println!(
        "1.100 Allocator (Vec::new_in)      -> {:?}",
        counting_allocator_demo()
    );
    println!(
        "1.100 DropGuard                    -> {:?}",
        drop_guard_demo()
    );
    println!(
        "1.100 conjure_zst                  -> {:?}",
        conjure_zst_demo()
    );
    println!(
        "1.100 Box/Rc/Arc::map              -> {:?}",
        smart_pointer_map_demo()
    );
    println!(
        "1.100 Box::take + Box::write       -> {:?}",
        box_take_write_demo()
    );
    println!(
        "1.100 bool::toggle                 -> {:?}",
        bool_toggle_demo()
    );
    println!(
        "1.100 Vec::from_fn                 -> {:?}",
        vec_from_fn_demo()
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn v1_86_apis() {
        assert_eq!(slice_get_disjoint_mut_demo(), [11, 33]);
        assert_eq!(hashmap_get_disjoint_mut_demo(), (11, 22));

        let (up, down) = next_up_next_down_demo();
        assert_eq!(up.to_bits(), 1.0f32.to_bits() + 1);
        assert_eq!(down.to_bits(), 1.0f32.to_bits() - 1);
        assert!(up > 1.0 && down < 1.0);

        assert_eq!(vec_pop_if_demo(), (Some(3), None, vec![1, 2]));
    }

    #[test]
    fn v1_87_apis() {
        assert_eq!(vec_extract_if_demo(), (vec![2, 4, 6], vec![1, 3, 5]));
        assert_eq!(pipe_roundtrip("hello pipe").unwrap(), "hello pipe");
        assert_eq!(*box_uninit_write_demo(), [1, 2, 3, 4]);
    }

    #[test]
    fn v1_88_and_v1_89_apis() {
        assert_eq!(
            hashmap_extract_if_demo(),
            (vec![(2, 20), (4, 40)], vec![(1, 10), (3, 30)])
        );

        let (ok_ok, ok_err, err_outer) = result_flatten_demo();
        assert_eq!(ok_ok, Ok(7));
        assert_eq!(ok_err, Err("内层错误"));
        assert_eq!(err_outer, Err("外层错误"));

        assert!(file_try_lock_roundtrip().unwrap());
    }

    #[test]
    fn v1_91_apis() {
        assert_eq!(
            btreemap_extract_if_demo(),
            (
                vec![(3, "three"), (4, "four")],
                vec![(1, "one"), (2, "two")]
            )
        );
        assert_eq!(strict_add_demo(200, 55), 255);
        let (two_mins, one_hour) = duration_constructors_demo();
        assert_eq!(two_mins, Duration::from_secs(120));
        assert_eq!(one_hour, Duration::from_secs(3600));
    }

    #[test]
    #[should_panic(expected = "overflow")]
    fn strict_add_panics_on_overflow() {
        let _ = strict_add_demo(u8::MAX, 1);
    }

    #[test]
    fn v1_92_and_v1_93_apis() {
        assert_eq!(new_zeroed_demo(), (0xDEAD_BEEF, 0, 0));
        assert_eq!(rwlock_downgrade_demo(), vec![1, 2, 3]);
        assert_eq!(raw_parts_roundtrip(), (String::from("rust"), vec![1, 2, 3]));
        assert_eq!(fmt_from_fn_demo(), "1-2");
    }

    #[test]
    fn v1_94_apis() {
        assert_eq!(array_windows_demo(), vec![[1, 2], [2, 3], [3, 4]]);
        let (before, forced, after, local_value) = lazylock_assoc_demo();
        assert_eq!(before, None);
        assert_eq!(forced, 42);
        assert_eq!(after, Some(42));
        assert_eq!(local_value, 8);
    }

    #[test]
    fn v1_95_apis() {
        assert_eq!(atomic_update_demo(), (false, true, true));
        assert_eq!(vec_push_mut_insert_mut_demo(), vec![1, 20, 3, 14]);
        assert_eq!(maybe_uninit_array_conversions_demo(), ([3, 4], [5, 6]));

        let os = cfg_select_demo();
        if cfg!(windows) {
            assert_eq!(os, "windows");
        } else if cfg!(unix) {
            assert_eq!(os, "unix");
        } else {
            assert_eq!(os, "other");
        }
    }

    #[test]
    fn v1_96_and_v1_97_apis() {
        assert_eq!(assert_matches_demo(), "全部模式匹配成功");
        assert_eq!(integer_bit_ops_demo(), (6, Some(5), Some(3), 32, 8));
        assert_eq!(0u32.bit_width(), 0);
        assert_eq!(0u32.highest_one(), None);
        assert_eq!(0u32.lowest_one(), None);
        assert_eq!(0u32.isolate_highest_one(), 0);
        assert_eq!(0u32.isolate_lowest_one(), 0);
    }

    #[test]
    fn v1_98_apis() {
        assert_eq!(
            num_buffer_demo(),
            (String::from("1972"), String::from("-1972"))
        );
        assert_eq!(substr_range_demo(), vec![(0, 1), (3, 4), (6, 7), (9, 10)]);
        // substr_range 不是搜索：字面量 "b" 不在 data 的地址范围内，find 才能搜索。
        assert_eq!(find_vs_substr_range_demo(), (Some(3), None));

        let (sum, standard) = algebraic_float_demo();
        assert_eq!(sum, standard);

        assert_eq!(
            utf16_constructors_demo(),
            (String::from("rs"), String::from("rs"))
        );
        assert_eq!(strip_circumfix_demo(), (Some("bold"), None));
        // 非法 UTF-16 会返回 Err，而不是 panic。
        assert!(String::from_utf16le(&[0x00, 0xD8]).is_err());
    }

    #[test]
    fn v1_99_apis() {
        assert_eq!(vec_parts_roundtrip(), vec![10, 20, 30]);
        assert_eq!(box_non_null_roundtrip(), 42);
        assert_eq!(layout_for_raw_pointer_demo(), (8, 8, 8));
    }

    #[test]
    fn v1_100_never_and_zst_apis() {
        assert_eq!(never_type_demo(), 7);
        let (empty, token) = conjure_zst_demo();
        assert!(empty.is_empty());
        assert_eq!(token, ZeroToken);
    }

    #[test]
    #[should_panic(expected = "永远不会正常返回")]
    fn never_returns_really_diverges() {
        never_returns();
    }

    #[test]
    fn v1_100_allocator_demo_balances() {
        let counters = Arc::new(AllocCounters::default());
        {
            let mut values: Vec<u32, CountingAlloc> =
                Vec::new_in(CountingAlloc::new(Arc::clone(&counters)));
            values.extend(1..=32);
        }
        assert!(counters.allocations.load(Ordering::Relaxed) > 0);
        assert_eq!(
            counters.allocations.load(Ordering::Relaxed),
            counters.deallocations.load(Ordering::Relaxed)
        );
        assert_eq!(counters.bytes_in_use.load(Ordering::Relaxed), 0);

        let (alive, after_drop, bytes_alive) = counting_allocator_demo();
        assert!(alive > 0);
        assert!(bytes_alive > 0);
        assert_eq!(alive, after_drop);
    }

    #[test]
    fn v1_100_drop_guard_and_smart_pointer_apis() {
        let (events, kept, count) = drop_guard_demo();
        assert_eq!(events, vec![String::from("drop:temp!!")]);
        assert_eq!(kept, "keep");
        assert_eq!(count, 1);

        assert_eq!(smart_pointer_map_demo(), (6, 4, 6));
        assert_eq!(box_take_write_demo(), 42);
        assert_eq!(bool_toggle_demo(), [true, false]);
        assert_eq!(vec_from_fn_demo(), vec![1, 2, 4, 8, 16, 32]);
        assert_eq!(Vec::from_fn(5, |index| index * index), vec![0, 1, 4, 9, 16]);
    }
}
