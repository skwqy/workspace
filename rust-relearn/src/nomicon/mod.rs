//! # 第二部分：Rustonomicon 对照代码
//!
//! 对应阅读材料：<https://nomicon.purewhite.io/>
//!
//! TRPL 教你“如何写出能编译的 safe Rust”；Rustonomicon 解释**安全边界在哪、`unsafe` 到底承诺了什么**。
//! 建议在读完 TRPL 第 15–19 章后按下面顺序读本目录：
//!
//! | 主题 | Nomicon 章节 | 代码入口 | 运行 |
//! |------|--------------|----------|------|
//! | 安全与 unsafe 边界 | Meet Safe and Unsafe | [`n01_safety`] | `tour nomicon 01` |
//! | 数据布局 | Data Layout | [`n02_layout`] | `tour nomicon 02` |
//! | 所有权、生命周期与型变 | Ownership and Lifetimes | [`n03_lifetimes`] | `tour nomicon 03` |
//! | 类型转换 | Type Conversions | [`n04_conversions`] | `tour nomicon 04` |
//! | 未初始化内存 | Uninitialized Memory | [`n05_uninit`] | `tour nomicon 05` |
//! | Drop、异常安全与泄漏 | Drop Check / Exception Safety | [`n06_drop_unwind`] | `tour nomicon 06` |
//! | FFI | Foreign Function Interface | [`n07_ffi`] | `tour nomicon 07` |
//! | 并发与 `Send`/`Sync` | Concurrency | [`n08_concurrency`] | `tour nomicon 08` |
//! | 手写 `MiniVec` | Implementing `Vec` | [`n09_minivec`] | `tour nomicon 09` |
//!
//! ## 读 `unsafe` 代码的三条纪律
//!
//! 1. **每个 `unsafe` 块 / `unsafe fn` / `unsafe trait` 都写契约**：调用者保证什么、实现者维护什么。
//! 2. **`unsafe fn` 内部仍然逐步写 `unsafe` 块**（2024 默认 `unsafe_op_in_unsafe_fn` 告警，本工程直接 deny）。
//! 3. **先问“这段 unsafe 能否用 safe 代码替代”**；性能理由要有测量，不能凭感觉。
//!
//! > 本目录的代码尽量做成“可运行的教材”，但 `unsafe` 的 soundness 不是靠测试证明的：
//! > 测试只覆盖样例输入。真实项目建议额外用 Miri、sanitizer、Loom（并发）与 fuzz 增加证据。

pub mod n01_safety;
pub mod n02_layout;
pub mod n03_lifetimes;
pub mod n04_conversions;
pub mod n05_uninit;
pub mod n06_drop_unwind;
pub mod n07_ffi;
pub mod n08_concurrency;
pub mod n09_minivec;

/// 一个 Nomicon 主题的目录项。
#[derive(Debug, Clone, Copy)]
pub struct Topic {
    /// 两位编号，如 `"01"`。
    pub key: &'static str,
    /// 标题。
    pub title: &'static str,
    /// 演示函数。
    pub run: fn(),
}

/// 全部 Nomicon 专题。
pub const TOPICS: &[Topic] = &[
    Topic {
        key: "01",
        title: "Nomicon 01 · 安全与 unsafe 边界",
        run: n01_safety::demo,
    },
    Topic {
        key: "02",
        title: "Nomicon 02 · 数据布局、对齐与 repr",
        run: n02_layout::demo,
    },
    Topic {
        key: "03",
        title: "Nomicon 03 · 生命周期、HRTB、型变与 PhantomData",
        run: n03_lifetimes::demo,
    },
    Topic {
        key: "04",
        title: "Nomicon 04 · 类型转换与强制转换",
        run: n04_conversions::demo,
    },
    Topic {
        key: "05",
        title: "Nomicon 05 · MaybeUninit 与未初始化内存",
        run: n05_uninit::demo,
    },
    Topic {
        key: "06",
        title: "Nomicon 06 · Drop、panic 安全与泄漏",
        run: n06_drop_unwind::demo,
    },
    Topic {
        key: "07",
        title: "Nomicon 07 · FFI：调用 C 与被 C 调用",
        run: n07_ffi::demo,
    },
    Topic {
        key: "08",
        title: "Nomicon 08 · UnsafeCell、原子与 Send/Sync",
        run: n08_concurrency::demo,
    },
    Topic {
        key: "09",
        title: "Nomicon 09 · 手写 MiniVec：原始指针与分配器",
        run: n09_minivec::demo,
    },
];

/// 按编号查找并运行一个 Nomicon 主题。
pub fn run_topic(key: &str) -> bool {
    let Some(topic) = TOPICS.iter().find(|topic| topic.key == key) else {
        return false;
    };
    println!("\n========== {} ==========", topic.title);
    (topic.run)();
    true
}
