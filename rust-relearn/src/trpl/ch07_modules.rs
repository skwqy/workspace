//! # TRPL 第 7 章 · 包、Crate 与模块
//!
//! **对应阅读**：[使用包、Crate 和模块管理不断增长的项目](https://kaisery.github.io/trpl-zh-cn/ch07-00-managing-growing-projects-with-packages-crates-and-modules.html)
//!
//! ## 先带走这三件事
//!
//! 1. **crate 是编译单元**：库 crate 有 `src/lib.rs`，二进制 crate 有 `src/main.rs` 或 `src/bin/*.rs`。
//!    一个 package 可以有 1 个库 + 多个二进制（本工程就是：`lib` + 3 个 `bin`）。
//! 2. **模块树 + 可见性**：默认私有；`pub` 对外，`pub(crate)` 整个 crate 可见，`pub(super)` 父模块可见。
//!    子模块可以访问祖先模块的私有项，反之不行。
//! 3. **`use` 只是路径别名**，不改变可见性；`pub use` 是再导出，能改善调用方的导入体验。
//!
//! ## 代码地图
//!
//! - [`front_of_house`]：用 `super::` 访问兄弟模块、用 `crate::` 绝对路径访问、`pub use` 再导出。
//! - [`back_of_house::Breakfast`]：结构体字段可以**部分公开**（公开 `toast`，私有 `seasonal_fruit` 用方法访问）。
//! - [`back_of_house::Appetizer`]：枚举只要 `pub enum`，所有变体自动公开。
//! - [`add_to_waitlist`]：根模块的 `pub use` 再导出，调用方不用写长路径。
//!
//! ## 真实工程里的模块文件布局
//!
//! - `src/trpl/mod.rs` + `src/trpl/ch07_modules.rs`：本工程采用 `mod.rs` 风格。
//! - 也可以写 `src/trpl.rs` + `src/trpl/ch07_modules.rs`（章节子模块直接放 `trpl` 目录）。
//! - 多文件模块是团队协作边界：**一个模块对外暴露的 `pub` 项越少，重构越自由**。
//!
//! ## 运行
//!
//! `cargo run --bin tour -- 07`；测试：`cargo test trpl::ch07_modules`

/// 前厅模块：模拟餐厅前端。
pub mod front_of_house {
    /// 接待模块。
    pub mod hosting {
        /// 添加到等位列表。
        pub fn add_to_waitlist() -> &'static str {
            "added to waitlist"
        }

        /// `pub(crate)`：整个 `rust_relearn` crate 都能用，但 crate 外看不到。
        pub(crate) fn seat_at_table() -> &'static str {
            "seated at table"
        }

        /// 私有辅助函数：只有宿主模块 `hosting` 及其子模块可以调用。
        fn normalize_name(name: &str) -> String {
            name.trim().to_lowercase()
        }

        /// 用私有辅助函数规范化名字。
        pub fn greet(name: &str) -> String {
            format!("welcome, {}", normalize_name(name))
        }
    }

    /// 服务模块：演示 `super::` 访问兄弟模块。
    pub mod serving {
        use super::hosting; // 兄弟模块：先从父模块开始找

        /// 下单：调用兄弟模块的公开函数。
        pub fn take_order() -> String {
            format!("order taken; {}", hosting::add_to_waitlist())
        }

        /// `pub(super)`：`front_of_house` 可以调用，外层拿不到。
        pub(super) fn note_for_manager() -> &'static str {
            "table 7 needs attention"
        }

        /// crate 级可见函数，给 `eat_at_restaurant` 用。
        pub(crate) fn serve_order() -> &'static str {
            "serving order"
        }
    }

    /// 在前厅吃饭：演示三种路径写法。
    pub fn eat_at_restaurant() -> Vec<String> {
        // 1. 绝对路径：从 crate 根开始。
        let a = crate::trpl::ch07_modules::front_of_house::hosting::add_to_waitlist();
        // 2. 相对路径：从当前模块开始。
        let b = hosting::seat_at_table();
        // 3. `use` 导入后写短路径。
        use self::serving::serve_order;
        let c = serve_order();
        // 父模块可以访问子模块的 `pub(super)` 项。
        let d = serving::note_for_manager();
        let e = serving::take_order();
        vec![a.to_owned(), b.to_owned(), c.to_owned(), d.to_owned(), e]
    }
}

/// 再导出：调用方可以直接 `use rust_relearn::trpl::ch07_modules::add_to_waitlist`。
pub use front_of_house::hosting::add_to_waitlist;

/// 后厨模块：演示字段级可见性与 enum。
pub mod back_of_house {
    /// 早餐：`toast` 公开，`seasonal_fruit` 私有。
    #[derive(Debug, Clone, PartialEq, Eq)]
    pub struct Breakfast {
        /// 公开字段：外部可以直接读写。
        pub toast: String,
        seasonal_fruit: String,
    }

    impl Breakfast {
        /// 因为存在私有字段，外部不能用结构体字面量直接构造，只能通过这个关联函数。
        pub fn summer(toast: &str) -> Self {
            Self {
                toast: toast.to_owned(),
                seasonal_fruit: String::from("peach"),
            }
        }

        /// 只读访问私有字段。
        pub fn fruit(&self) -> &str {
            &self.seasonal_fruit
        }

        /// 通过公开方法修改私有字段。
        pub fn change_fruit(&mut self, fruit: &str) {
            self.seasonal_fruit = fruit.to_owned();
        }
    }

    /// 枚举只要整体 `pub`，所有变体都是公开的。
    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    pub enum Appetizer {
        /// 汤。
        Soup,
        /// 沙拉。
        Salad,
    }
}

/// 模块与路径演示。
pub fn demo() {
    let lines = front_of_house::eat_at_restaurant();
    println!("[ch07] eat_at_restaurant = {lines:?}");
    println!("[ch07] re-export add_to_waitlist() = {}", add_to_waitlist());
    println!(
        "[ch07] greet = {}",
        front_of_house::hosting::greet("  Alice  ")
    );

    let mut breakfast = back_of_house::Breakfast::summer("rye");
    breakfast.toast = String::from("wheat"); // 公开字段可直接改
    breakfast.change_fruit("banana");
    println!(
        "[ch07] breakfast = {breakfast:?}, fruit = {}",
        breakfast.fruit()
    );
    println!("[ch07] appetizer = {:?}", back_of_house::Appetizer::Soup);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sibling_and_parent_paths_work() {
        assert_eq!(
            front_of_house::hosting::add_to_waitlist(),
            "added to waitlist"
        );
        assert_eq!(
            front_of_house::serving::take_order(),
            "order taken; added to waitlist"
        );
        // note_for_manager 是 pub(super)：只有 front_of_house 能调用，测试模块在更外层，
        // 所以要通过 front_of_house 公开的 eat_at_restaurant 间接观察它。
        let lines = front_of_house::eat_at_restaurant();
        assert!(lines.iter().any(|line| line == "table 7 needs attention"));
    }

    #[test]
    fn private_helper_is_reachable_via_public_wrapper() {
        assert_eq!(front_of_house::hosting::greet("  Bob "), "welcome, bob");
        // 下面这行无法编译：私有函数对测试模块也不可见（测试模块是 hosting 的子模块？不，是祖先的兄弟）。
        // front_of_house::hosting::normalize_name("x");
    }

    #[test]
    fn breakfast_encapsulates_private_field() {
        let mut b = back_of_house::Breakfast::summer("rye");
        assert_eq!(b.toast, "rye");
        assert_eq!(b.fruit(), "peach");
        b.change_fruit("apple");
        assert_eq!(b.fruit(), "apple");
    }

    #[test]
    fn pub_use_shortens_path() {
        // 通过模块根部的 `pub use` 直接调用。
        assert_eq!(add_to_waitlist(), "added to waitlist");
        assert_eq!(
            back_of_house::Appetizer::Salad,
            back_of_house::Appetizer::Salad
        );
    }
}
