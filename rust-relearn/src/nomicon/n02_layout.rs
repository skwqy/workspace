//! # Nomicon 02 · Data Layout（数据布局与对齐）
//!
//! **对应阅读**：[Data Layout](https://nomicon.purewhite.io/data-layout.html)、[Type Layout](https://doc.rust-lang.org/reference/type-layout.html)
//!
//! ## 先带走这三件事
//!
//! 1. 默认 `repr(Rust)` **不保证字段顺序**：编译器可以重排字段来减少填充（padding），并可能做 niche 优化。
//! 2. 跨 FFI / 二进制布局 / 内存映射时用 `#[repr(C)]`：字段按声明顺序、按 C ABI 对齐；
//!    `#[repr(transparent)]` 保证与唯一非零大小字段布局相同；`#[repr(align(N))]` / `#[repr(packed)]` 改变对齐。
//! 3. 大小 = 字段 + 填充；对齐 = 每个字段对齐的最大值（受 `repr(align)` 影响），总大小是**对齐的整数倍**。
//!
//! ## 关键概念
//!
//! - [`CStruct`]：`u8, u32, u16` 在 `repr(C)` 下偏移为 0、4、8，总大小 12（尾部填充 2 字节）。
//! - [`Aligned`]：`#[repr(C, align(16))]` 强制 16 字节对齐，大小变成 16。
//! - [`RustDefault`]：`repr(Rust)` 的字段可能被重排，不能依赖 `offset_of!` 的固定值（测试只检查大小上界）。
//! - [`Meters`]：`repr(transparent)` 与 `f64` 完全同布局，常用于 newtype。
//! - [`Packed`] + [`read_packed_b`]：`repr(packed)` 下字段可能未对齐，读字段引用会 UB；要用
//!   `addr_of!` + `read_unaligned()`。
//! - [`Color`]：`repr(u8)` 给枚举固定判别值宽度；`Option<Color>` / `Option<NonZeroU32>` 利用 niche（无效位模式）不额外占空间。
//! - [`Layout`]：运行时分配器接口需要“大小 + 对齐”二元组；`Layout` 的 `extend` / `pad_to_align` 描述嵌套布局。
//!
//! ## 常见坑
//!
//! - 不要对 `repr(Rust)` 结构体的字段偏移/大小做任何跨编译器版本的假设；需要稳定布局就用 `repr(C)`。
//! - `repr(packed)` 结构体上**不能**直接 `&packed.field`（会生成未对齐引用，UB）；用 `read_unaligned`。
//! - 不要用 `std::mem::zeroed::<T>()` 给任意 `T` 清零：`&str`、`NonZeroU8`、`bool` 等零字节不是合法值。
//! - 对齐影响 `Layout`：分配时 `Layout` 必须与释放时一致，且对齐至少为 1 的 2 的幂。
//!
//! ## 运行
//!
//! `cargo run --bin tour -- nomicon 02`；测试：`cargo test nomicon::n02_layout`

use std::alloc::Layout;
use std::mem::{align_of, offset_of, size_of};
use std::num::NonZeroU32;
use std::ptr::addr_of;

/// C 兼容布局：模拟 `struct { uint8_t a; uint32_t b; uint16_t c; }`。
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CStruct {
    /// 偏移 0。
    pub a: u8,
    /// 偏移 4（前面填充 3 字节）。
    pub b: u32,
    /// 偏移 8。
    pub c: u16,
}

/// 默认 Rust 布局：可能被编译器重排（例如把 `u64` 放最前面）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RustDefault {
    /// 默认布局下不保证偏移。
    pub a: u8,
    /// 默认布局下不保证偏移。
    pub b: u64,
    /// 默认布局下不保证偏移。
    pub c: u8,
}

/// 强制 16 字节对齐：即使字段只有 8 字节，大小也会补齐到 16。
#[repr(C, align(16))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Aligned {
    /// 8 字节字段。
    pub x: u64,
}

/// `repr(transparent)`：与内部唯一非零字段布局完全相同。
#[repr(transparent)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Meters(pub f64);

/// `repr(u8)` 枚举：每个值占 1 字节，`1..=3` 之外的位模式是 niche。
#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Color {
    /// 红。
    Red = 1,
    /// 绿。
    Green = 2,
    /// 蓝。
    Blue = 3,
}

/// 紧凑布局：`a` 后面 `b` 不对齐，总大小 5、对齐 1。
#[repr(C, packed)]
pub struct Packed {
    /// 偏移 0。
    pub a: u8,
    /// 偏移 1（未对齐）。
    pub b: u32,
}

/// 安全读取 `Packed::b`：不能取 `&packed.b`，只能是 `read_unaligned`。
pub fn read_packed_b(packed: &Packed) -> u32 {
    // SAFETY: `addr_of!(packed.b)` 合法且指向已初始化的 u32；该地址可能未对齐，
    // 所以用 `read_unaligned` 按值读取，不创建引用。
    unsafe { addr_of!(packed.b).read_unaligned() }
}

/// 手写构造 `Packed`，避免在未对齐字段上写值。
pub const fn packed(a: u8, b: u32) -> Packed {
    Packed { a, b }
}

/// `u32` / `f32` 的 union：必须用 `unsafe` 读取非最后写入的字段。
#[repr(C)]
#[derive(Clone, Copy)]
pub union IntOrFloat {
    /// 按整数位模式解释。
    pub int: u32,
    /// 按 IEEE-754 单精度解释。
    pub float: f32,
}

/// 数据布局与 niche 优化摘要（便于打印与断言）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LayoutSummary {
    /// `size_of::<CStruct>()`。
    pub c_size: usize,
    /// `align_of::<CStruct>()`。
    pub c_align: usize,
    /// 字段 `a` 偏移。
    pub c_a: usize,
    /// 字段 `b` 偏移。
    pub c_b: usize,
    /// 字段 `c` 偏移。
    pub c_c: usize,
    /// `Packed` 大小。
    pub packed_size: usize,
    /// `Packed` 对齐。
    pub packed_align: usize,
    /// `Option<&u32>` 的大小。
    pub opt_ref: usize,
    /// `&u32` 的大小。
    pub plain_ref: usize,
    /// `Option<NonZeroU32>` 的大小。
    pub opt_nonzero: usize,
}

/// 收集本机布局数据。
pub fn layout_summary() -> LayoutSummary {
    LayoutSummary {
        c_size: size_of::<CStruct>(),
        c_align: align_of::<CStruct>(),
        c_a: offset_of!(CStruct, a),
        c_b: offset_of!(CStruct, b),
        c_c: offset_of!(CStruct, c),
        packed_size: size_of::<Packed>(),
        packed_align: align_of::<Packed>(),
        opt_ref: size_of::<Option<&'static u32>>(),
        plain_ref: size_of::<&'static u32>(),
        opt_nonzero: size_of::<Option<NonZeroU32>>(),
    }
}

/// `Layout` API 演示：大小/对齐、数组布局、填充、拼接。
pub fn layout_api_demo() -> (Layout, Layout, Layout, Layout) {
    let c = Layout::new::<CStruct>();
    let array = Layout::array::<u32>(5).expect("5 个 u32 的布局有效");
    let padded = Layout::from_size_align(3, 4)
        .expect("有效参数")
        .pad_to_align();
    // `extend` 返回 `(合并后的 Layout, 为了对齐插入的填充字节数)`，先解构再补齐尾部填充。
    let (extended, padding) = Layout::from_size_align(1, 4)
        .expect("有效参数")
        .extend(Layout::new::<u32>())
        .expect("拼接不会溢出");
    assert!(padding > 0);
    let combined = extended.pad_to_align();
    (c, array, padded, combined)
}

/// 演示。
pub fn demo() {
    let summary = layout_summary();
    println!("[n02] CStruct = {summary:?}");

    let aligned = Aligned { x: 42 };
    println!(
        "[n02] Aligned: size={} align={} addr%16={}",
        size_of::<Aligned>(),
        align_of::<Aligned>(),
        (&aligned as *const Aligned) as usize % 16
    );
    println!(
        "[n02] RustDefault: size={} align={}（字段顺序不保证，不要依赖 offset）",
        size_of::<RustDefault>(),
        align_of::<RustDefault>()
    );
    println!(
        "[n02] Meters: size={} align={}（与 f64 相同：{} / {}）",
        size_of::<Meters>(),
        align_of::<Meters>(),
        size_of::<f64>(),
        align_of::<f64>()
    );

    let packed_value = packed(0x12, 0xDEAD_BEEF);
    println!(
        "[n02] Packed: size={} align={} offset(b)={} b={:#x}",
        size_of::<Packed>(),
        align_of::<Packed>(),
        offset_of!(Packed, b),
        read_packed_b(&packed_value)
    );

    println!(
        "[n02] Color: size={} Option<Color>: size={}（niche 优化）",
        size_of::<Color>(),
        size_of::<Option<Color>>()
    );
    println!(
        "[n02] Option<NonZeroU32>: size={} vs Option<u32>: size={}",
        size_of::<Option<NonZeroU32>>(),
        size_of::<Option<u32>>()
    );

    let value = IntOrFloat { int: 0x3F80_0000 }; // 1.0f32 的位模式
    // SAFETY: 写入的是 int，但所有 u32 位模式都是合法的 f32（IEEE-754 允许任意位模式）。
    let float = unsafe { value.float };
    println!("[n02] union int->float = {float}（更推荐 f32::from_bits）");

    let (c, array, padded, combined) = layout_api_demo();
    println!("[n02] Layout CStruct = {c:?}");
    println!("[n02] Layout [u32; 5] = {array:?}");
    println!("[n02] Layout (3,4).pad_to_align = {padded:?}");
    println!("[n02] Layout (1,4).extend(u32).pad = {combined:?}");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repr_c_layout_is_predictable() {
        let summary = layout_summary();
        assert_eq!(summary.c_size, 12);
        assert_eq!(summary.c_align, 4);
        assert_eq!((summary.c_a, summary.c_b, summary.c_c), (0, 4, 8));
    }

    #[test]
    fn aligned_and_transparent_layouts() {
        assert_eq!(align_of::<Aligned>(), 16);
        assert_eq!(size_of::<Aligned>(), 16);
        assert_eq!(size_of::<Meters>(), size_of::<f64>());
        assert_eq!(align_of::<Meters>(), align_of::<f64>());
        assert_eq!(Meters(2.5).0, 2.5);
    }

    #[test]
    fn rust_default_layout_is_not_asserted_field_by_field() {
        // 只断言大小至少覆盖字段之和；不同编译器版本可能重排字段，不能断言具体 offset。
        assert!(size_of::<RustDefault>() >= 10);
        assert!(align_of::<RustDefault>() >= 8);
    }

    #[test]
    fn packed_reads_without_unaligned_reference() {
        assert_eq!(size_of::<Packed>(), 5);
        assert_eq!(align_of::<Packed>(), 1);
        assert_eq!(offset_of!(Packed, b), 1);
        let value = packed(7, 0x1234_5678);
        assert_eq!(read_packed_b(&value), 0x1234_5678);
        assert_eq!(value.a, 7);
    }

    #[test]
    fn niche_optimization_saves_space() {
        let summary = layout_summary();
        assert_eq!(summary.opt_ref, summary.plain_ref);
        assert_eq!(size_of::<Option<NonZeroU32>>(), 4);
        assert_eq!(size_of::<Option<Color>>(), 1);
        assert_eq!(size_of::<Option<u32>>(), 8);
    }

    #[test]
    fn union_punning_matches_from_bits() {
        let value = IntOrFloat {
            int: 1.0f32.to_bits(),
        };
        // SAFETY: 任何 u32 位模式对 f32 都合法。
        let float = unsafe { value.float };
        assert_eq!(float, 1.0);
        assert_eq!(float.to_bits(), 0x3F80_0000);
        assert_eq!(f32::from_bits(0x3F80_0000), 1.0);
    }

    #[test]
    fn zero_sized_types_have_zero_size_and_align_one() {
        #[derive(Debug, PartialEq, Eq)]
        struct Marker;
        let marker = Marker;
        assert_eq!(std::mem::size_of_val(&marker), 0);
        assert_eq!(size_of::<Marker>(), 0);
        assert_eq!(align_of::<Marker>(), 1);
        assert_eq!(size_of::<[Marker; 100]>(), 0);
    }

    #[test]
    fn alloc_layout_math() {
        let (c, array, padded, combined) = layout_api_demo();
        assert_eq!(c.size(), 12);
        assert_eq!(c.align(), 4);
        assert_eq!(array.size(), 20);
        assert_eq!(padded.size(), 4);
        assert_eq!(combined.size(), 8);
        assert!(Layout::from_size_align(3, 3).is_err()); // 对齐必须是 2 的幂
        assert!(Layout::array::<u32>(usize::MAX).is_err()); // 大小溢出
    }
}
