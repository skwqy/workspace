//! # Nomicon 05 · Uninitialized Memory（`MaybeUninit` 与未初始化内存）
//!
//! **对应阅读**：[Checked Uninitialized Memory](https://nomicon.purewhite.io/unchecked-uninit.html)、
//! [MaybeUninit](https://doc.rust-lang.org/std/mem/union.MaybeUninit.html)
//!
//! ## 先带走这三件事
//!
//! 1. Rust 里“未初始化”不是随便写写的概念：**读取未初始化的 `T` 是 UB**；
//!    `MaybeUninit<T>` 是标准库给你的合法容器，允许暂时持有“未初始化但已分配”的存储。
//! 2. 初始化后才可 `assume_init()` / `assume_init_read()` / `assume_init_drop()`；
//!    未初始化的 `MaybeUninit<T>` **不会**自动 drop 里面的 `T`（因此 drop 责任在调用者）。
//! 3. 只分配不初始化用 `MaybeUninit<T>` / `Vec::spare_capacity_mut()`；`mem::zeroed()` 只对
//!    “全零位模式合法”的类型安全（`u8`、`[u8; N]` 等），对 `&str`、`bool`、`NonZero*` 是 UB。
//!
//! ## 代码地图
//!
//! - [`init_array`]：用 `[const { MaybeUninit::uninit() }; N]` 初始化数组，全部写完后安全 `assume_init`。
//! - [`Slot`]：带 `initialized` 标记的槽位，覆盖写会 drop 旧值、`take()` 移出值、`Drop` 释放仍存活的值。
//! - [`spare_capacity_demo`]：向 `Vec` 的未初始化容量写入，再 `set_len`（必须证明前 len 个已初始化）。
//! - [`maybe_uninit_array_conversions`]：1.95 稳定的 `[MaybeUninit<T>; N] <-> MaybeUninit<[T; N]>`。
//! - [`drop_initialized_elements`]：封装 1.93 稳定的 `[MaybeUninit<T>]::assume_init_drop`（全部初始化才能调用）。
//!
//! ## 为什么 `init_array` 在闭包 panic 时只是泄漏、不会 UB
//!
//! 如果 `init` 在写第 `k` 个元素时 panic，`[MaybeUninit<T>; N]` 里前 `k-1` 个 `T` 已经被写入，
//! 但数组类型是 `MaybeUninit<T>`，它的 `Drop` 什么都不做，所以这些值**泄漏**而不是被错误释放；
//! 未写入的槽位也从未被当作 `T` 读取。代价是泄漏（safe），收益是绝不出 UB。
//! （生产级库会再加一个 drop guard 把已初始化元素 drop 掉，见 Nomicon 的 `ArrayVec` 讨论。）
//!
//! ## 运行
//!
//! `cargo run --bin tour -- nomicon 05`；测试：`cargo test nomicon::n05_uninit`

use std::mem::MaybeUninit;

/// 安全地构造一个长度为 `N` 的数组：逐个写入，全部写完才 `assume_init`。
///
/// 若 `init` panic，已写入的元素会泄漏（不会 double-drop，也不会读未初始化内存）。
pub fn init_array<T, const N: usize>(mut init: impl FnMut(usize) -> T) -> [T; N] {
    let mut array: [MaybeUninit<T>; N] = [const { MaybeUninit::uninit() }; N];
    for (index, slot) in array.iter_mut().enumerate() {
        slot.write(init(index));
    }
    // 1.95 起 `[MaybeUninit<T>; N]` 可转成 `MaybeUninit<[T; N]>`（文档见下方转换函数）。
    let whole: MaybeUninit<[T; N]> = array.into();
    // SAFETY: 上面循环为每个 index 调用了 write，N 个元素全部初始化。
    unsafe { whole.assume_init() }
}

/// 带初始化标记的槽位：安全封装 `MaybeUninit<T>` 的写入、覆盖、取出与析构。
pub struct Slot<T> {
    value: MaybeUninit<T>,
    initialized: bool,
}

impl<T> Slot<T> {
    /// 新建空槽位。
    pub const fn new() -> Self {
        Self {
            value: MaybeUninit::uninit(),
            initialized: false,
        }
    }

    /// 是否当前持有已初始化的值。
    pub const fn is_initialized(&self) -> bool {
        self.initialized
    }

    /// 写入一个新值；如果原来已有值，先 drop 旧值。
    pub fn write(&mut self, value: T) {
        if self.initialized {
            // SAFETY: initialized == true，说明 value 是有效且尚未被移走的 T。
            unsafe { self.value.assume_init_drop() };
        }
        self.value.write(value);
        self.initialized = true;
    }

    /// 取出值并把槽位恢复为未初始化状态；空槽位返回 `None`。
    pub fn take(&mut self) -> Option<T> {
        if !self.initialized {
            return None;
        }
        self.initialized = false;
        // SAFETY: initialized 为 true，value 中是一个有效且不再被其他引用使用的 T；
        // 先把标记置 false 再读取，避免 panic 时重复 drop（assume_init_read 不会 panic）。
        Some(unsafe { self.value.assume_init_read() })
    }

    /// 只读访问已初始化的值。
    pub fn get(&self) -> Option<&T> {
        if self.initialized {
            // SAFETY: initialized == true。
            Some(unsafe { self.value.assume_init_ref() })
        } else {
            None
        }
    }
}

impl<T> Default for Slot<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Drop for Slot<T> {
    fn drop(&mut self) {
        if self.initialized {
            // SAFETY: initialized == true，drop 时值仍然有效且只被 drop 这一次。
            unsafe { self.value.assume_init_drop() };
        }
    }
}

/// 向 `Vec` 的未初始化容量写入，再一次性设置长度。
pub fn spare_capacity_demo() -> Vec<u32> {
    let mut values: Vec<u32> = Vec::with_capacity(4);
    {
        let spare = values.spare_capacity_mut();
        spare[0].write(10);
        spare[1].write(20);
        spare[2].write(30);
    }
    // SAFETY: 前 3 个元素已经通过 `MaybeUninit::write` 初始化，且容量 >= 3。
    unsafe {
        values.set_len(3);
    }
    values
}

/// 1.95 稳定：`[MaybeUninit<T>; N]` 与 `MaybeUninit<[T; N]>` 互转。
pub fn maybe_uninit_array_conversions() -> ([u8; 2], [u8; 2]) {
    let parts: [MaybeUninit<u8>; 2] = [MaybeUninit::new(1), MaybeUninit::new(2)];
    let whole: MaybeUninit<[u8; 2]> = parts.into();
    // SAFETY: 两个元素都用 MaybeUninit::new 初始化。
    let array: [u8; 2] = unsafe { whole.assume_init() };

    let back: [MaybeUninit<u8>; 2] = MaybeUninit::new([3, 4]).into();
    // SAFETY: back 来自已初始化的 [3, 4]。
    let again: [u8; 2] = [unsafe { back[0].assume_init() }, unsafe {
        back[1].assume_init()
    }];
    (array, again)
}

/// 1.93 稳定：对全部初始化的 `[MaybeUninit<T>]` 原地 drop 所有值。
///
/// 调用后这些槽位被视为未初始化；调用者必须保证每个元素都已初始化。
///
/// # Safety
///
/// 切片中每个元素都必须已初始化；本函数内部用 `unsafe` 调用 `assume_init_drop`。
pub unsafe fn drop_initialized_elements<T>(slice: &mut [MaybeUninit<T>]) {
    // SAFETY: 由调用者保证全部元素已初始化。
    unsafe { slice.assume_init_drop() };
}

/// 演示。
pub fn demo() {
    let squares: [i32; 5] = init_array(|index| {
        let value = index as i32;
        value * value
    });
    println!("[n05] init_array squares = {squares:?}");

    let mut slot: Slot<String> = Slot::new();
    println!(
        "[n05] empty slot initialized? {}，get={:?}",
        slot.is_initialized(),
        slot.get()
    );
    slot.write(String::from("first"));
    slot.write(String::from("second")); // 旧值在这里被 drop
    let value = slot.take();
    println!(
        "[n05] after take -> {value:?}，slot initialized? {}",
        slot.is_initialized()
    );
    slot.write(String::from("third")); // Drop 时会释放
    println!("[n05] before drop get = {:?}", slot.get());

    println!("[n05] spare_capacity_demo = {:?}", spare_capacity_demo());
    let (a, b) = maybe_uninit_array_conversions();
    println!("[n05] MaybeUninit array conversions = {a:?} / {b:?}");

    let mut slots: [MaybeUninit<String>; 2] = [const { MaybeUninit::uninit() }; 2];
    slots[0].write(String::from("x"));
    slots[1].write(String::from("y"));
    // SAFETY: 两个元素都已初始化。
    unsafe { drop_initialized_elements(&mut slots) };
    println!("[n05] drop_initialized_elements 已安全释放 2 个 String");
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::panic::{AssertUnwindSafe, catch_unwind};
    use std::rc::Rc;

    #[derive(Debug)]
    struct DropSpy {
        id: u32,
        drops: Rc<Cell<usize>>,
    }

    impl DropSpy {
        fn new(id: u32, drops: &Rc<Cell<usize>>) -> Self {
            Self {
                id,
                drops: Rc::clone(drops),
            }
        }
    }

    impl Drop for DropSpy {
        fn drop(&mut self) {
            self.drops.set(self.drops.get() + 1);
        }
    }

    #[test]
    fn init_array_initializes_every_slot_in_order() {
        assert_eq!(init_array::<i32, 0>(|_| unreachable!()), []);
        assert_eq!(init_array(|index| index * 2), [0, 2, 4, 6]);
        let strings: [String; 2] = init_array(|index| format!("s{index}"));
        assert_eq!(strings, ["s0", "s1"]);
    }

    #[test]
    fn init_array_panic_leaks_initialized_values_but_never_double_drops() {
        let drops = Rc::new(Cell::new(0));
        let drops_for_closure = Rc::clone(&drops);
        let result = catch_unwind(AssertUnwindSafe(|| {
            init_array::<DropSpy, 4>(|index| {
                if index == 2 {
                    panic!("故意在写第三个元素时 panic");
                }
                DropSpy::new(index as u32, &drops_for_closure)
            })
        }));
        assert!(result.is_err());
        // 前两个已写入的 DropSpy 没有被 drop：它们的内存随数组一起被遗忘（泄漏，安全）。
        assert_eq!(drops.get(), 0);
    }

    #[test]
    fn slot_write_overwrites_take_and_drop_are_balanced() {
        let drops = Rc::new(Cell::new(0));
        {
            let mut slot: Slot<DropSpy> = Slot::new();
            assert!(slot.get().is_none());
            assert!(slot.take().is_none());

            slot.write(DropSpy::new(1, &drops));
            assert_eq!(drops.get(), 0);
            assert_eq!(slot.get().map(|spy| spy.id), Some(1));

            // 覆盖写：旧值立即 drop。
            slot.write(DropSpy::new(2, &drops));
            assert_eq!(drops.get(), 1);
            assert_eq!(slot.get().map(|spy| spy.id), Some(2));

            // take 把值移出，槽位不再负责 drop。
            let taken = slot.take().expect("已初始化");
            assert_eq!(taken.id, 2);
            assert_eq!(drops.get(), 1);
            assert!(!slot.is_initialized());
            drop(taken);
            assert_eq!(drops.get(), 2);

            // 再写一个，留给 Slot::drop 释放。
            slot.write(DropSpy::new(3, &drops));
        }
        assert_eq!(drops.get(), 3);
    }

    #[test]
    fn spare_capacity_then_set_len() {
        let values = spare_capacity_demo();
        assert_eq!(values, vec![10, 20, 30]);
        assert_eq!(values.len(), 3);
        assert!(values.capacity() >= 4);
    }

    #[test]
    fn array_conversions_round_trip() {
        assert_eq!(maybe_uninit_array_conversions(), ([1, 2], [3, 4]));
    }

    #[test]
    fn slice_assume_init_drop_drops_values_once() {
        let drops = Rc::new(Cell::new(0));
        let mut slots: [MaybeUninit<DropSpy>; 3] = [const { MaybeUninit::uninit() }; 3];
        for (index, slot) in slots.iter_mut().enumerate() {
            slot.write(DropSpy::new(index as u32, &drops));
        }
        // SAFETY: 三个槽位都已初始化。
        unsafe { drop_initialized_elements(&mut slots) };
        assert_eq!(drops.get(), 3);
        // 之后 slots 视为未初始化；不要再调用 assume_init_drop，也不应把它们当 T 读取。
    }

    #[test]
    fn slot_accepts_zero_sized_types_and_refs() {
        let mut slot: Slot<()> = Slot::new();
        slot.write(());
        assert_eq!(slot.take(), Some(()));
        let value = 5;
        let mut ref_slot: Slot<&i32> = Slot::new();
        ref_slot.write(&value);
        assert_eq!(ref_slot.take(), Some(&value));
    }
}
