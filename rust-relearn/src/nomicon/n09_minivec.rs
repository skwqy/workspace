//! # Nomicon 09 · Implementing `Vec`：手写 `MiniVec<T>`
//!
//! **对应阅读**：[Implementing Vec](https://nomicon.purewhite.io/vec.html)
//!
//! 这是 Nomicon 部分的总练习：把前面所有 unsafe 工具拼成一个**安全的容器 API**。
//! 对外所有方法都是 safe 的；所有裸指针、分配、`drop_in_place` 都锁在实现里。
//!
//! ## 不变量（每个方法都要维护）
//!
//! 1. `ptr` 指向一块由 `Global` 按 `Layout::array::<T>(cap)` 分配的内存（`cap == 0` 时是 `NonNull::dangling()`）。
//! 2. 前 `len..=0` 个元素已初始化，`len <= cap`；第 `len..cap` 个槽位未初始化。
//! 3. `T` 是零大小类型（ZST）时不做分配，`cap == usize::MAX`，`ptr` 是对齐的悬垂指针。
//! 4. `&self` / `&mut self` 保证独占访问，不会与内部裸指针操作同时暴露引用。
//!
//! ## 对应关系
//!
//! | MiniVec 方法 | 安全要点 |
//! |--------------|----------|
//! | [`MiniVec::new`] / [`MiniVec::with_capacity`] | 空指针用 `NonNull::dangling()`；分配失败用 `handle_alloc_error` |
//! | [`MiniVec::push`] | 先扩容再 `ptr.add(len).write(value)`；`len` 最后加一（panic 时保持旧 `len`） |
//! | [`MiniVec::pop`] | 先 `len -= 1` 再 `read()`；移出的值不再属于容器 |
//! | [`MiniVec::reserve`] | 用 `realloc` 扩容，保持旧元素；记录新的 `cap` |
//! | [`Drop`] | 先 `drop_in_place` 所有已初始化元素，再按同一 `Layout` `dealloc` |
//! | [`Deref`] | 用 `from_raw_parts` 借用前 `len` 个元素，生命周期绑定 `&self` |
//!
//! ## 已知简化（教学版与 std Vec 的差距）
//!
//! - 元素 `Drop` 时若 panic，剩余元素和内存会泄漏（安全但不是 std 的完整异常安全实现）。
//! - 没有 `insert` / `remove` / `drain` / `spare_capacity_mut` 等高级 API。
//! - `reserve` 每次按 `max(required, cap*2, 4)` 增长，使用全局分配器 `Global`；
//!   1.100 的 `Allocator` API 版见 `modern::m06_allocator_dropguard`。
//! - 没跑 Miri 的测试不足以证明 soundness；这只是“可读教材”。
//!
//! ## 运行
//!
//! `cargo run --bin tour -- nomicon 09`；测试：`cargo test nomicon::n09_minivec`

use std::alloc::{self, Layout};
use std::fmt;
use std::marker::PhantomData;
use std::ops::{Deref, DerefMut};
use std::ptr::{self, NonNull};

/// 一个简化版 `Vec<T>`：连续堆内存 + 长度 + 容量。
pub struct MiniVec<T> {
    ptr: NonNull<T>,
    len: usize,
    cap: usize,
    /// 逻辑上拥有 `T`，用于 drop check 与 auto traits 推断。
    _marker: PhantomData<T>,
}

// SAFETY: `MiniVec` 拥有它分配的缓冲区，不存在共享内部可变性；把所有权移到别的线程
// 等价于移动 `T` 的数组，因此 `T: Send` 时可 `Send`。
unsafe impl<T: Send> Send for MiniVec<T> {}

// SAFETY: 共享 `&MiniVec<T>` 只暴露 `&[T]`，因此 `T: Sync` 时多个线程共享引用安全。
unsafe impl<T: Sync> Sync for MiniVec<T> {}

impl<T> MiniVec<T> {
    /// 创建空向量，不分配内存。
    pub const fn new() -> Self {
        Self {
            ptr: NonNull::dangling(),
            len: 0,
            // ZST 永远不会分配，容量视为 usize::MAX（与 std Vec 类似）。
            cap: if size_of::<T>() == 0 { usize::MAX } else { 0 },
            _marker: PhantomData,
        }
    }

    /// 创建至少能容纳 `capacity` 个元素、长度为 0 的向量。
    pub fn with_capacity(capacity: usize) -> Self {
        if size_of::<T>() == 0 {
            return Self::new();
        }
        if capacity == 0 {
            return Self::new();
        }
        let layout = Layout::array::<T>(capacity).expect("容量过大导致布局溢出");
        // SAFETY: layout 的大小 > 0（T 非 ZST 且 capacity > 0）。
        let raw = unsafe { alloc::alloc(layout) };
        let Some(ptr) = NonNull::new(raw.cast::<T>()) else {
            alloc::handle_alloc_error(layout);
        };
        Self {
            ptr,
            len: 0,
            cap: capacity,
            _marker: PhantomData,
        }
    }

    /// 当前长度。
    pub const fn len(&self) -> usize {
        self.len
    }

    /// 是否为空。
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// 当前容量。
    pub const fn capacity(&self) -> usize {
        self.cap
    }

    /// 返回指向缓冲区首元素的裸指针（未初始化槽位也可能在范围内）。
    pub const fn as_ptr(&self) -> *const T {
        self.ptr.as_ptr()
    }

    /// 返回可写裸指针。
    pub fn as_mut_ptr(&mut self) -> *mut T {
        self.ptr.as_ptr()
    }

    /// 以切片查看已初始化元素。
    pub fn as_slice(&self) -> &[T] {
        // SAFETY: 前 len 个元素已初始化且在分配内；生命周期绑定 &self，期间不会扩容/移动。
        unsafe { std::slice::from_raw_parts(self.ptr.as_ptr(), self.len) }
    }

    /// 以可变切片查看已初始化元素。
    pub fn as_mut_slice(&mut self) -> &mut [T] {
        // SAFETY: 同 as_slice，且 &mut self 保证独占访问。
        unsafe { std::slice::from_raw_parts_mut(self.ptr.as_ptr(), self.len) }
    }

    /// 确保还能再容纳 `additional` 个元素。
    ///
    /// # Panics
    ///
    /// `len + additional` 溢出时 panic（先检查，绝不会先分配再溢出）。
    pub fn reserve(&mut self, additional: usize) {
        let required = self.len.checked_add(additional).expect("容量溢出");
        if required <= self.cap {
            return;
        }
        if size_of::<T>() == 0 {
            return;
        }
        // 至少翻倍，且给一个最小容量 4，避免第一次 push 后每次只扩 1。
        let new_cap = required.max(self.cap.saturating_mul(2)).max(4);
        self.realloc_to(new_cap);
    }

    /// 扩容到 `new_cap`（必须大于当前 `cap`，仅用于非 ZST）。
    fn realloc_to(&mut self, new_cap: usize) {
        debug_assert!(new_cap > self.cap);
        debug_assert!(size_of::<T>() != 0);
        let new_layout = Layout::array::<T>(new_cap).expect("容量过大导致布局溢出");

        let raw = if self.cap == 0 {
            // SAFETY: new_layout 大小 > 0（T 非 ZST，new_cap >= 1）。
            unsafe { alloc::alloc(new_layout) }
        } else {
            let old_layout = Layout::array::<T>(self.cap).expect("旧容量布局一定有效");
            // SAFETY: ptr 由 Global 按 old_layout 分配，new_layout 具有相同的对齐（相同 T），
            // 且 new_layout.size() > 0；成功后旧指针失效，失败时旧分配仍有效。
            unsafe {
                alloc::realloc(
                    self.ptr.as_ptr().cast::<u8>(),
                    old_layout,
                    new_layout.size(),
                )
            }
        };
        let Some(ptr) = NonNull::new(raw.cast::<T>()) else {
            alloc::handle_alloc_error(new_layout);
        };
        self.ptr = ptr;
        self.cap = new_cap;
    }

    /// 在末尾追加一个元素；必要时扩容。
    pub fn push(&mut self, value: T) {
        if self.len == self.cap {
            self.reserve(1);
        }
        // SAFETY:
        // - 对非 ZST：扩容后 len < cap，`ptr.add(len)` 指向分配内未初始化的有效槽位。
        // - 对 ZST：cap = usize::MAX，`ptr` 是 aligned dangling，add(len) 偏移为 0，
        //   `write` 对 ZST 不需要真实内存。
        // - 先 write 再 len += 1：如果 write 不可能 panic（它只是移动值），长度保持正确。
        unsafe {
            self.ptr.as_ptr().add(self.len).write(value);
        }
        self.len += 1;
    }

    /// 弹出并返回最后一个元素。
    pub fn pop(&mut self) -> Option<T> {
        if self.len == 0 {
            return None;
        }
        self.len -= 1;
        // SAFETY: len 减一后指向最后一个已初始化元素；该元素被读出并移交给调用者，
        // 不再属于容器，Drop 时不会再次释放它。
        Some(unsafe { self.ptr.as_ptr().add(self.len).read() })
    }
}

impl<T> Default for MiniVec<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Drop for MiniVec<T> {
    fn drop(&mut self) {
        // 先丢弃已初始化的元素。即使某个 T::drop panic，dealloc 会被跳过（泄漏，安全）。
        if self.len != 0 {
            // SAFETY: 前 len 个元素都已初始化且不会在其他地方再被 drop；
            // `&mut self` 保证没有存活的元素借用。
            unsafe {
                ptr::drop_in_place(ptr::slice_from_raw_parts_mut(self.ptr.as_ptr(), self.len));
            }
        }
        // 再释放缓冲区。ZST 或 cap == 0 时没有分配。
        if size_of::<T>() != 0 && self.cap != 0 {
            let layout = Layout::array::<T>(self.cap).expect("容量对应的布局有效");
            // SAFETY: ptr 由 Global 按同一 layout 分配，且没有其他引用。
            unsafe {
                alloc::dealloc(self.ptr.as_ptr().cast::<u8>(), layout);
            }
        }
    }
}

impl<T> Deref for MiniVec<T> {
    type Target = [T];

    fn deref(&self) -> &[T] {
        self.as_slice()
    }
}

impl<T> DerefMut for MiniVec<T> {
    fn deref_mut(&mut self) -> &mut [T] {
        self.as_mut_slice()
    }
}

impl<'a, T> IntoIterator for &'a MiniVec<T> {
    type Item = &'a T;
    type IntoIter = std::slice::Iter<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.as_slice().iter()
    }
}

impl<'a, T> IntoIterator for &'a mut MiniVec<T> {
    type Item = &'a mut T;
    type IntoIter = std::slice::IterMut<'a, T>;

    fn into_iter(self) -> Self::IntoIter {
        self.as_mut_slice().iter_mut()
    }
}

impl<T> FromIterator<T> for MiniVec<T> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        let iter = iter.into_iter();
        let (lower, _) = iter.size_hint();
        let mut values = MiniVec::with_capacity(lower);
        for value in iter {
            values.push(value);
        }
        values
    }
}

impl<T: fmt::Debug> fmt::Debug for MiniVec<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.as_slice()).finish()
    }
}

impl<T: PartialEq> PartialEq for MiniVec<T> {
    fn eq(&self, other: &Self) -> bool {
        self.as_slice() == other.as_slice()
    }
}

impl<T: Eq> Eq for MiniVec<T> {}

/// 演示。
pub fn demo() {
    let mut values = MiniVec::with_capacity(2);
    println!(
        "[n09] 初始：len={} cap={} slice={:?}",
        values.len(),
        values.capacity(),
        values.as_slice()
    );
    for value in [1, 2, 3, 4, 5] {
        values.push(value);
    }
    println!(
        "[n09] push 5 个后：len={} cap={} slice={:?}",
        values.len(),
        values.capacity(),
        values.as_slice()
    );
    println!(
        "[n09] pop = {:?}，slice = {:?}",
        values.pop(),
        values.as_slice()
    );

    let strings: MiniVec<String> = ["a", "b"].into_iter().map(String::from).collect();
    println!("[n09] FromIterator -> {strings:?}");
    println!("[n09] 迭代求和 = {}", values.iter().sum::<i32>());

    let mut zsts: MiniVec<()> = MiniVec::new();
    zsts.push(());
    zsts.push(());
    println!(
        "[n09] ZST：len={} cap={} slice={:?}",
        zsts.len(),
        zsts.capacity(),
        zsts.as_slice()
    );
    println!("[n09] ZST pop = {:?}", zsts.pop());
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    #[derive(Debug)]
    struct DropSpy {
        id: i32,
        drops: Rc<Cell<usize>>,
    }

    impl DropSpy {
        fn new(id: i32, drops: &Rc<Cell<usize>>) -> Self {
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
    fn new_is_empty_and_with_capacity_allocates() {
        let empty: MiniVec<i32> = MiniVec::new();
        assert!(empty.is_empty());
        assert_eq!(empty.len(), 0);
        assert_eq!(empty.capacity(), 0);
        assert_eq!(empty.as_slice(), &[] as &[i32]);
        assert_eq!(MiniVec::<i32>::default().capacity(), 0);

        let reserved: MiniVec<i32> = MiniVec::with_capacity(8);
        assert_eq!(reserved.len(), 0);
        assert_eq!(reserved.capacity(), 8);
        let zero_cap: MiniVec<String> = MiniVec::with_capacity(0);
        assert_eq!(zero_cap.capacity(), 0);
    }

    #[test]
    fn push_pop_and_growth_preserve_values() {
        let mut values = MiniVec::new();
        for i in 0..100 {
            values.push(i);
            assert_eq!(values.len(), i as usize + 1);
        }
        assert!(values.capacity() >= 100);
        assert_eq!(values.as_slice(), &(0..100).collect::<Vec<_>>()[..]);
        assert_eq!(values.pop(), Some(99));
        assert_eq!(values.len(), 99);

        // 手动 reserve 不应该缩小容量。
        let capacity_before = values.capacity();
        values.reserve(0);
        assert_eq!(values.capacity(), capacity_before);
        values.reserve(capacity_before + 10);
        assert!(values.capacity() >= capacity_before + 10);
    }

    #[test]
    #[should_panic(expected = "容量溢出")]
    fn reserve_overflow_panics_before_allocating() {
        let mut values: MiniVec<u8> = MiniVec::new();
        values.push(1);
        values.reserve(usize::MAX);
    }

    #[test]
    fn dropping_vector_drops_all_elements_exactly_once() {
        let drops = Rc::new(Cell::new(0));
        {
            let mut values = MiniVec::new();
            for id in 0..10 {
                values.push(DropSpy::new(id, &drops));
            }
            // 弹出其中一个，它的所有权交给调用者。
            let popped = values.pop().expect("非空");
            assert_eq!(popped.id, 9);
            assert_eq!(drops.get(), 0);
            // popped 离开作用域被 drop；向量里还剩 9 个。
            drop(popped);
            assert_eq!(drops.get(), 1);
        }
        assert_eq!(drops.get(), 10);
    }

    #[test]
    fn deref_slice_methods_and_mutation() {
        let mut values: MiniVec<String> = MiniVec::new();
        values.push(String::from("b"));
        values.push(String::from("a"));
        values.push(String::from("c"));
        values.sort();
        assert_eq!(values.as_slice(), &["a", "b", "c"]);
        for value in &mut values {
            value.push('!');
        }
        assert_eq!(
            values.iter().map(String::as_str).collect::<Vec<_>>(),
            ["a!", "b!", "c!"]
        );
        assert_eq!(values.first().map(String::as_str), Some("a!"));
        assert_eq!(&values[1], "b!");
    }

    #[test]
    fn zero_sized_types_do_not_allocate() {
        let mut values: MiniVec<()> = MiniVec::new();
        assert_eq!(values.capacity(), usize::MAX);
        for _ in 0..1000 {
            values.push(());
        }
        assert_eq!(values.len(), 1000);
        assert_eq!(values.as_slice().len(), 1000);
        assert_eq!(values.pop(), Some(()));
        assert_eq!(values.len(), 999);

        let from_iter: MiniVec<()> = std::iter::repeat_n((), 5).collect();
        assert_eq!(from_iter.len(), 5);
        assert_eq!(from_iter.capacity(), usize::MAX);
    }

    #[test]
    fn collect_debug_partial_eq_and_reallocation_with_non_copy() {
        let words: MiniVec<String> = ["hello", "world", "rust", "vec"]
            .into_iter()
            .map(String::from)
            .collect();
        assert_eq!(words.len(), 4);
        assert_eq!(words.capacity(), 4);
        assert_eq!(
            format!("{words:?}"),
            "[\"hello\", \"world\", \"rust\", \"vec\"]"
        );

        let same: MiniVec<String> = words.iter().cloned().collect();
        assert_eq!(words, same);
        let mut more = words;
        more.push(String::from("extra"));
        assert!(more.capacity() >= 5);
        assert_eq!(more.len(), 5);
        assert_ne!(more, same);
    }
}
