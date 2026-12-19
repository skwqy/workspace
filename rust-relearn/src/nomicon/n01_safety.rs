//! # Nomicon 01 · Meet Safe and Unsafe（安全与 unsafe 边界）
//!
//! **对应阅读**：[Meet Safe and Unsafe](https://nomicon.purewhite.io/meet-safe-and-unsafe.html)
//!
//! ## 核心定义
//!
//! - **Safe Rust**：编译器保证“只要代码通过借用检查，就不会出现未定义行为（UB）”。
//! - **Unsafe Rust**：允许你做编译器无法验证的操作（裸指针解引用、调用 `unsafe fn` 等），
//!   代价是**你必须自己证明安全**。`unsafe` 不会关闭借用检查，也不会让类型检查变松。
//! - **Soundness（可靠性）**：一个公开的安全 API 必须保证**任何安全调用者**都无法触发 UB。
//!   只要存在一种安全调用方式能触发 UB，这个 API 就是 unsound（有 bug）。
//!
//! ## unsafe 的五类操作（TRPL 第 19 章也列过）
//!
//! 1. 解引用裸指针 `*const T` / `*mut T`
//! 2. 调用 `unsafe fn`（包括 `extern` 函数）
//! 3. 读写可变静态量 `static mut`（2024 中取引用直接报错）
//! 4. 实现 `unsafe trait`（如 `Send` / `Sync` / `GlobalAlloc` / `Allocator`）
//! 5. 访问 `union` 字段
//!
//! ## 安全抽象的样子
//!
//! [`split_at_mut_manual`] 是一个**安全的**函数：内部用了裸指针，但调用者不需要写 `unsafe`。
//! 这份“把 unsafe 关在笼子里”的封装就是 Rust 标准库的核心设计：`Vec`、`String`、`split_at_mut`
//! 内部大量 unsafe，对外的安全 API 保证不变量。
//!
//! ```compile_fail,E0133
//! use rust_relearn::nomicon::n01_safety::get_unchecked_ref;
//! let values = [1, 2, 3];
//! // 错误：调用 unsafe fn 必须在 unsafe 块中，并给出证明
//! let value = get_unchecked_ref(&values, 0);
//! println!("{value}");
//! ```
//!
//! ## 运行
//!
//! `cargo run --bin tour -- nomicon 01`；测试：`cargo test nomicon::n01_safety`

/// 手写 `split_at_mut`：把一个可变切片在 `mid` 处拆成两半。
///
/// 这是一个**安全函数**：所有 `unsafe` 都封装在内部，调用者无法违反内存安全。
///
/// # Panics
///
/// `mid > slice.len()` 时 panic。
pub fn split_at_mut_manual<T>(slice: &mut [T], mid: usize) -> (&mut [T], &mut [T]) {
    let len = slice.len();
    assert!(mid <= len, "mid={mid} 超出切片长度 {len}");
    // 边界情况直接复用标准库，避免构造零长度的裸指针切片。
    if mid == 0 || mid == len {
        return slice.split_at_mut(mid);
    }

    let ptr = slice.as_mut_ptr();
    // SAFETY:
    // 1. `ptr` 来自一个有效的 `&mut [T]`，对 `len` 个元素有效且按 `T` 对齐。
    // 2. `mid <= len`，所以 `[0, mid)` 与 `[mid, len)` 都在同一分配内。
    // 3. 两段区间不重叠（mid 为分界），因此同时产生两个 `&mut [T]` 不违反别名规则。
    // 4. 从此之后不再通过原来的 `slice` 访问数据；返回的两个引用寿命由函数签名绑定到输入借用，
    //    调用者无法在它们存活时再访问原切片。
    unsafe {
        let left = std::slice::from_raw_parts_mut(ptr, mid);
        let right = std::slice::from_raw_parts_mut(ptr.add(mid), len - mid);
        (left, right)
    }
}

/// 手写 `get_unchecked`：不做越界检查，但把 `unsafe` 前置条件写进文档。
///
/// # Safety
///
/// 调用者必须保证 `index < slice.len()`。若越界，返回的引用指向无效内存，属于 UB。
pub unsafe fn get_unchecked_ref<T>(slice: &[T], index: usize) -> &T {
    // SAFETY: 调用者按 # Safety 保证 index < slice.len()。
    unsafe { slice.get_unchecked(index) }
}

/// 一个**安全封装**示例：在不确定长度时返回 `None`，只有长度足够才读取前 4 字节。
///
/// 注意这里其实可以完全用 safe 的 `try_into` 完成——这正是第一条纪律：
/// **能用 safe 代码就别写 unsafe**。
pub fn read_u32_le_prefix(bytes: &[u8]) -> Option<u32> {
    let head: [u8; 4] = bytes.get(..4)?.try_into().ok()?;
    Some(u32::from_le_bytes(head))
}

/// 设计安全 API 时的自检清单。
pub fn soundness_checklist() -> [&'static str; 6] {
    [
        "每个 unsafe 块是否明确写出 SAFETY 前提？",
        "是否存在 safe 替代方案？性能理由是否有基准数据？",
        "公开 API 是否对任意安全调用者都保持不变量？",
        "裸指针/Vec::set_len/MaybeUninit 的不变量是否被封装？",
        "是否考虑了 panic、提前返回与 Drop 路径上的清理？",
        "是否用 Miri / sanitizer / 针对性测试覆盖边界输入？",
    ]
}

/// 演示。
pub fn demo() {
    let mut values = [1, 2, 3, 4, 5, 6];
    let (left, right) = split_at_mut_manual(&mut values, 3);
    left[0] = 10;
    right[0] = 40;
    println!("[n01] split_at_mut_manual -> left={left:?}, right={right:?}");

    let empty: &mut [i32] = &mut [];
    let (a, b) = split_at_mut_manual(empty, 0);
    println!("[n01] 空切片拆分 -> ({a:?}, {b:?})");

    let data = [7, 8, 9];
    // SAFETY: 下标 2 小于 data.len() == 3。
    let last = unsafe { get_unchecked_ref(&data, 2) };
    println!("[n01] get_unchecked_ref(&data, 2) = {last}");

    println!(
        "[n01] read_u32_le_prefix([1,0,0,0]) = {:?}",
        read_u32_le_prefix(&[1, 0, 0, 0])
    );
    for (index, item) in soundness_checklist().iter().enumerate() {
        println!("[n01] {}. {item}", index + 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_at_mut_manual_keeps_all_elements() {
        let mut values: Vec<i32> = (0..10).collect();
        let (left, right) = split_at_mut_manual(&mut values, 4);
        assert_eq!(left, &mut [0, 1, 2, 3]);
        assert_eq!(right, &mut [4, 5, 6, 7, 8, 9]);
        left[1] = 100;
        right[0] = 200;
        assert_eq!(values, vec![0, 100, 2, 3, 200, 5, 6, 7, 8, 9]);
    }

    #[test]
    fn split_at_mut_manual_boundaries() {
        let mut empty: Vec<u8> = Vec::new();
        let (a, b) = split_at_mut_manual(&mut empty, 0);
        assert!(a.is_empty() && b.is_empty());

        let mut one = vec![String::from("only")];
        let (a, b) = split_at_mut_manual(&mut one, 0);
        assert!(a.is_empty());
        assert_eq!(b, &mut [String::from("only")]);

        let mut three = vec![1, 2, 3];
        let (a, b) = split_at_mut_manual(&mut three, 3);
        assert_eq!(a, &mut [1, 2, 3]);
        assert!(b.is_empty());
    }

    #[test]
    #[should_panic(expected = "超出切片长度")]
    fn split_at_mut_manual_rejects_out_of_range() {
        let mut values = [1, 2, 3];
        let _ = split_at_mut_manual(&mut values, 4);
    }

    #[test]
    fn unchecked_read_with_valid_index() {
        let values = [String::from("a"), String::from("b")];
        // SAFETY: index 1 < values.len()
        assert_eq!(unsafe { get_unchecked_ref(&values, 1) }, "b");
        assert_eq!(read_u32_le_prefix(&[1, 0, 0, 0]), Some(1));
        assert_eq!(read_u32_le_prefix(&[1, 2, 3]), None);
        assert_eq!(read_u32_le_prefix(&[]), None);
    }
}
