//! # Nomicon 07 · FFI（Foreign Function Interface）
//!
//! **对应阅读**：[FFI](https://nomicon.purewhite.io/ffi.html)、[Calling foreign functions](https://nomicon.purewhite.io/ffi-intro.html)、[FFI 与 panic](https://nomicon.purewhite.io/ffi.html)
//!
//! ## 先带走这三件事
//!
//! 1. **2024 Edition 要求 `unsafe extern "C" { ... }`**，导出的 Rust 函数属性要写 `#[unsafe(no_mangle)]`；
//!    调用 `extern` 函数、解引用指针都要 `unsafe`，并写清调用者/实现者契约。
//! 2. **C 与 Rust 的边界要显式对齐**：`#[repr(C)]` 结构体、`c_char`/`c_int`/`size_t` 等 C 类型、
//!    `CString`/`CStr` 处理 NUL 结尾字符串、缓冲区指针+长度、明确谁分配谁释放。
//! 3. **panic 绝不能跨过非 Rust ABI 边界**（未定义行为）；在 `extern "C"` 函数里用
//!    `catch_unwind` 兜住，并把结果映射为错误码 / 空指针。注意 `panic = "abort"` 时无法捕获。
//!
//! ## 代码地图
//!
//! - [`c_strlen`] / [`c_strlen_from_str`]：调用 C 标准库 `strlen`，安全封装 + `CString` 处理 NUL。
//! - [`c_strlen_raw`]：处理可能为 NULL 的裸指针（`unsafe fn` 带 `# Safety`）。
//! - [`Point`]：`#[repr(C)]` 的跨语言结构体。
//! - [`rust_add_i32`]：导出 `extern "C"` 函数，C 侧可以链接 `rust_add_i32` 符号。
//! - [`apply_callback`]：把 Rust `extern "C" fn` 函数指针传进来调用（C 侧回调 Rust 的模型）。
//! - [`rust_checked_div`]：在 FFI 边界内 `catch_unwind`，panic 不越过 ABI 边界。
//! - [`owned_cstring_roundtrip`]：`CString::into_raw` → `from_raw` 的所有权往返。
//!
//! ## 常见坑
//!
//! - `CString::new("a\0b")` 失败：C 字符串内部不允许 NUL 字节。
//! - 把 `&str` 的指针和长度传给 C 后，C 若保存了指针，Rust 侧必须保证内存在 C 使用期间有效。
//! - C 返回值可能为 NULL / 负数错误码；Rust 侧不要直接 `from_ptr`，先判空。
//! - 跨 FFI 的整数宽度不要凭感觉：`c_int` 不等于 `i32` 在所有的目标上都成立（尽量用 `c_int`/`c_long`）。
//! - `#[unsafe(no_mangle)]` 符号全局唯一，多个库重名会在链接期冲突；不安全属性要写明原因。
//!
//! ## 运行
//!
//! `cargo run --bin tour -- nomicon 07`；测试：`cargo test nomicon::n07_ffi`

use std::ffi::{CStr, CString, NulError, c_char};
use std::panic::{AssertUnwindSafe, catch_unwind};

// 2024 Edition：extern 块必须整体 unsafe；块内每个函数都是 unsafe 调用。
unsafe extern "C" {
    fn strlen(s: *const c_char) -> usize;
}

/// 调用 C 的 `strlen`（安全封装：输入是已经验证过 NUL 结尾的 `CStr`）。
pub fn c_strlen(text: &CStr) -> usize {
    // SAFETY: `CStr` 保证指针非空、以 NUL 结尾且在调用期间有效；`strlen` 只读且不会越过 NUL。
    unsafe { strlen(text.as_ptr()) }
}

/// 从 Rust 字符串创建临时 C 字符串并求字节长度。
pub fn c_strlen_from_str(text: &str) -> Result<usize, NulError> {
    let c_string = CString::new(text)?;
    Ok(c_strlen(c_string.as_c_str()))
}

/// 处理可能为 NULL 的 C 字符串指针。
///
/// # Safety
///
/// `ptr` 必须为空指针，或者是由 C 分配的、在本次调用期间有效的 NUL 结尾字符串指针。
pub unsafe fn c_strlen_raw(ptr: *const c_char) -> Option<usize> {
    if ptr.is_null() {
        return None;
    }
    // SAFETY: 调用者保证非空指针是合法的 NUL 结尾 C 字符串。
    Some(unsafe { strlen(ptr) })
}

/// 与 C ABI 兼容的坐标结构体。
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Point {
    /// 横坐标。
    pub x: f64,
    /// 纵坐标。
    pub y: f64,
}

impl Point {
    /// 创建点。
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }
}

/// 导出给 C 调用的函数：不 panic，溢出用 `wrapping_add` 明确语义。
///
/// 在 2024 中 `#[unsafe(no_mangle)]` 必须写在 `unsafe(...)` 里，表示你确认符号名唯一且 ABI 正确。
#[unsafe(no_mangle)]
pub extern "C" fn rust_add_i32(left: i32, right: i32) -> i32 {
    left.wrapping_add(right)
}

/// `extern "C"` 函数指针类型。
pub type IntCallback = extern "C" fn(i32) -> i32;

/// 对切片每个元素应用一个 C ABI 回调；演示 C -> Rust 的函数指针传递模型。
pub fn apply_callback(values: &mut [i32], callback: IntCallback) {
    for value in values {
        *value = callback(*value);
    }
}

/// 示例回调：平方。
extern "C" fn square(value: i32) -> i32 {
    value.wrapping_mul(value)
}

/// 导出给 C 的除法函数：在边界内捕获 panic，避免展开跨过 C ABI。
///
/// 返回 `-1` 表示除数 0（教学用；真实 API 应用单独的错误码/out 参数）。
#[unsafe(no_mangle)]
pub extern "C" fn rust_checked_div(dividend: i32, divisor: i32) -> i32 {
    let result = catch_unwind(AssertUnwindSafe(|| {
        if divisor == 0 {
            panic!("除数不能为 0");
        }
        dividend / divisor
    }));
    result.unwrap_or(-1)
}

/// `CString::into_raw` 交出所有权，再 `CString::from_raw` 收回；中间没有 C 释放它。
pub fn owned_cstring_roundtrip(text: &str) -> Result<String, NulError> {
    let original = CString::new(text)?;
    let raw = original.into_raw();
    // SAFETY: `raw` 来自同一个 `CString` 的 `into_raw`，中间没有其他代码释放或修改它，
    // 现在把所有权收回给一个新的 `CString`，随后由它正常释放。
    let recovered = unsafe { CString::from_raw(raw) };
    Ok(recovered.to_string_lossy().into_owned())
}

/// 演示。
pub fn demo() {
    println!("[n07] c_strlen(c\"hello\") = {}", c_strlen(c"hello"));
    println!(
        "[n07] c_strlen_from_str(\"你好\") = {:?}",
        c_strlen_from_str("你好")
    );
    println!(
        "[n07] c_strlen_from_str(\"a\\0b\") = {:?}",
        c_strlen_from_str("a\0b").map_err(|e| e.to_string())
    );

    let c_string = CString::new("raw pointer").expect("无 NUL");
    // SAFETY: c_string.as_ptr() 指向有效的 NUL 结尾字符串，且 c_string 在调用期间存活。
    let raw_len = unsafe { c_strlen_raw(c_string.as_ptr()) };
    // SAFETY: 空指针是允许的输入，函数会返回 None。
    let null_len = unsafe { c_strlen_raw(std::ptr::null()) };
    println!("[n07] c_strlen_raw(valid) = {raw_len:?}，c_strlen_raw(NULL) = {null_len:?}");

    let point = Point::new(1.5, 2.5);
    println!(
        "[n07] repr(C) Point = {point:?}，size = {}",
        std::mem::size_of::<Point>()
    );
    println!("[n07] rust_add_i32(40, 2) = {}", rust_add_i32(40, 2));

    let mut values = [1, 2, 3, 4];
    apply_callback(&mut values, square);
    println!("[n07] apply_callback(square) = {values:?}");

    println!(
        "[n07] rust_checked_div(10, 2) = {}",
        rust_checked_div(10, 2)
    );
    println!(
        "[n07] rust_checked_div(10, 0) = {}（panic 被边界捕获）",
        rust_checked_div(10, 0)
    );
    println!(
        "[n07] owned_cstring_roundtrip(\"Rust FFI\") = {:?}",
        owned_cstring_roundtrip("Rust FFI")
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calls_c_strlen_through_cstr_and_cstring() {
        assert_eq!(c_strlen(c""), 0);
        assert_eq!(c_strlen(c"hello"), 5);
        assert_eq!(c_strlen_from_str("hello"), Ok(5));
        assert_eq!(c_strlen_from_str("你好"), Ok(6)); // UTF-8 字节数
        assert!(c_strlen_from_str("a\0b").is_err());
    }

    #[test]
    fn raw_pointer_handles_null_and_valid() {
        let c_string = CString::new("abc").unwrap();
        // SAFETY: 非空且 NUL 结尾。
        assert_eq!(unsafe { c_strlen_raw(c_string.as_ptr()) }, Some(3));
        // SAFETY: 空指针允许。
        assert_eq!(unsafe { c_strlen_raw(std::ptr::null()) }, None);
    }

    #[test]
    fn repr_c_struct_has_c_layout() {
        assert_eq!(std::mem::size_of::<Point>(), 16);
        assert_eq!(std::mem::align_of::<Point>(), 8);
        let point = Point::new(3.0, 4.0);
        assert_eq!(point.x, 3.0);
        assert_eq!(point.y, 4.0);
    }

    #[test]
    fn exported_function_has_c_callable_signature() {
        let function: extern "C" fn(i32, i32) -> i32 = rust_add_i32;
        assert_eq!(function(20, 22), 42);
        assert_eq!(rust_add_i32(i32::MAX, 1), i32::MIN); // wrapping，而不是 panic
    }

    #[test]
    fn callbacks_and_panic_boundary() {
        let mut values = [1, 2, 3, 4];
        apply_callback(&mut values, square);
        assert_eq!(values, [1, 4, 9, 16]);

        assert_eq!(rust_checked_div(10, 2), 5);
        assert_eq!(rust_checked_div(10, 0), -1);
    }

    #[test]
    fn cstring_ownership_roundtrip() {
        assert_eq!(
            owned_cstring_roundtrip("Rust FFI").as_deref(),
            Ok("Rust FFI")
        );
        assert!(owned_cstring_roundtrip("bad\0input").is_err());
    }

    #[test]
    fn c_char_literal_is_cstr() {
        let literal: &CStr = c"hello";
        assert_eq!(literal.to_bytes(), b"hello");
        assert_eq!(literal.to_str(), Ok("hello"));
    }
}
