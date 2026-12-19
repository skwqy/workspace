//! # TRPL 第 17 章 · 面向对象编程特性
//!
//! **对应阅读**：[Rust 的面向对象编程特性](https://kaisery.github.io/trpl-zh-cn/ch17-00-oop.html)
//!
//! ## 先带走这三件事
//!
//! 1. Rust 没有继承，但有 **trait 对象** `Box<dyn Trait>` / `&dyn Trait` 做运行时多态，
//!    以及泛型 `T: Trait` 做静态多态。`dyn` 有 vtable 间接调用成本，但类型可混合。
//! 2. **dyn 兼容（object safety）**：trait 不能有返回 `Self` 的方法、不能有泛型方法（除非 `where Self: Sized`），
//!    不能有未指定 `Self: Sized` 的关联函数等。下面有 `compile_fail` 例子。
//! 3. 状态模式可以用 `Box<dyn State>` 实现，但 Rust 里更常用**枚举 + `match`** 或**类型状态**：
//!    把合法状态转换写进类型，让非法状态根本编译不过。
//!
//! ## 代码地图
//!
//! - [`Draw`] / [`Screen`] / [`Button`] / [`SelectBox`]：`Box<dyn Draw>` 图形界面。
//! - [`Post`] 与私有 `State`：TRPL 的状态模式（`Draft -> PendingReview -> Published`）。
//! - [`BlogPost`] + [`BlogState`]：枚举版本，更符合 Rust 习惯，穷尽匹配状态转换。
//! - [`Shape`]：同一问题的枚举版（面积/描述），与 `Box<dyn>` 做对照。
//!
//! ## 下面这个 trait 不能当 `dyn` 用（E0038）
//!
//! ```compile_fail,E0038
//! trait NotObjectSafe {
//!     fn clone_me(&self) -> Self; // 返回 Self，编译器不知道 dyn NotObjectSafe 的大小
//! }
//! fn use_dynamic(value: &dyn NotObjectSafe) {
//!     let _ = value;
//! }
//! ```
//!
//! ## 运行
//!
//! `cargo run --bin tour -- 17`；测试：`cargo test trpl::ch17_oop`

/// GUI 组件的绘制接口。
pub trait Draw {
    /// 返回组件的绘制描述（为了便于测试返回 String；真实 GUI 会直接画到上下文）。
    fn draw(&self) -> String;
}

/// 按钮组件。
#[derive(Debug, Clone)]
pub struct Button {
    /// 按钮文字。
    pub label: String,
    /// 宽度。
    pub width: u32,
}

impl Draw for Button {
    fn draw(&self) -> String {
        format!("[Button: {} (w={})]", self.label, self.width)
    }
}

/// 下拉框组件。
#[derive(Debug, Clone)]
pub struct SelectBox {
    /// 选项。
    pub options: Vec<String>,
}

impl Draw for SelectBox {
    fn draw(&self) -> String {
        format!("[SelectBox: {}]", self.options.join("/"))
    }
}

/// 屏幕：持有多个 `Box<dyn Draw>`，不同类型组件放在同一个 Vec 里。
#[derive(Default)]
pub struct Screen {
    /// 组件列表。
    pub components: Vec<Box<dyn Draw>>,
}

impl Screen {
    /// 渲染所有组件。
    pub fn run(&self) -> Vec<String> {
        self.components
            .iter()
            .map(|component| component.draw())
            .collect()
    }
}

// ---------- 状态模式（trait 对象版） ----------

/// 文章状态接口。`request_review` / `approve` 取得 `Box<Self>` 的所有权并返回新状态。
trait State {
    fn request_review(self: Box<Self>) -> Box<dyn State>;
    fn approve(self: Box<Self>) -> Box<dyn State>;
    fn content<'a>(&self, _post: &'a Post) -> &'a str {
        ""
    }
}

struct Draft;
impl State for Draft {
    fn request_review(self: Box<Self>) -> Box<dyn State> {
        Box::new(PendingReview)
    }
    fn approve(self: Box<Self>) -> Box<dyn State> {
        self // 草稿不能直接 approve
    }
}

struct PendingReview;
impl State for PendingReview {
    fn request_review(self: Box<Self>) -> Box<dyn State> {
        self // 等待审核时重复提交保持原状态
    }
    fn approve(self: Box<Self>) -> Box<dyn State> {
        Box::new(Published)
    }
}

struct Published;
impl State for Published {
    fn request_review(self: Box<Self>) -> Box<dyn State> {
        self
    }
    fn approve(self: Box<Self>) -> Box<dyn State> {
        self
    }
    fn content<'a>(&self, post: &'a Post) -> &'a str {
        &post.content
    }
}

/// 状态模式版文章。
pub struct Post {
    state: Option<Box<dyn State>>,
    content: String,
}

impl Post {
    /// 新建空草稿。
    pub fn new() -> Self {
        Self {
            state: Some(Box::new(Draft)),
            content: String::new(),
        }
    }

    /// 追加正文。
    pub fn add_text(&mut self, text: &str) {
        self.content.push_str(text);
    }

    /// 只有已发布状态才返回正文。
    pub fn content(&self) -> &str {
        self.state.as_ref().map_or("", |state| state.content(self))
    }

    /// 请求审核。
    pub fn request_review(&mut self) {
        if let Some(state) = self.state.take() {
            self.state = Some(state.request_review());
        }
    }

    /// 审核通过。
    pub fn approve(&mut self) {
        if let Some(state) = self.state.take() {
            self.state = Some(state.approve());
        }
    }
}

impl Default for Post {
    fn default() -> Self {
        Self::new()
    }
}

// ---------- 同一需求的枚举版（更 Rust 风格） ----------

/// 博客文章状态。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlogState {
    /// 草稿。
    Draft,
    /// 待审核。
    PendingReview,
    /// 已发布。
    Published,
}

/// 枚举状态版文章：状态只有一个字段，转换用 `match` 穷尽检查。
#[derive(Debug, Clone)]
pub struct BlogPost {
    /// 当前状态。
    pub state: BlogState,
    /// 正文。
    pub content: String,
}

impl BlogPost {
    /// 新建草稿。
    pub fn new(content: &str) -> Self {
        Self {
            state: BlogState::Draft,
            content: content.to_owned(),
        }
    }

    /// 请求审核：只有草稿会进入待审核。
    pub fn request_review(&mut self) {
        if self.state == BlogState::Draft {
            self.state = BlogState::PendingReview;
        }
    }

    /// 审核通过：只有待审核会变成已发布。
    pub fn approve(&mut self) {
        if self.state == BlogState::PendingReview {
            self.state = BlogState::Published;
        }
    }

    /// 只有已发布才能看到内容。
    pub fn visible_content(&self) -> Option<&str> {
        match self.state {
            BlogState::Published => Some(&self.content),
            BlogState::Draft | BlogState::PendingReview => None,
        }
    }
}

/// 枚举版图形：与 `Box<dyn Draw>` 对照——所有类型必须在定义时列举完，但分发零成本（`match`）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shape {
    /// 圆。
    Circle { radius: u32 },
    /// 矩形。
    Rectangle { width: u32, height: u32 },
}

impl Shape {
    /// 面积（整数近似，只用于演示）。
    pub fn area(&self) -> u32 {
        match self {
            Shape::Circle { radius } => 3 * radius * radius,
            Shape::Rectangle { width, height } => width * height,
        }
    }
}

/// 演示。
pub fn demo() {
    let screen = Screen {
        components: vec![
            Box::new(Button {
                label: String::from("OK"),
                width: 80,
            }),
            Box::new(SelectBox {
                options: vec![String::from("Rust"), String::from("Cargo")],
            }),
        ],
    };
    println!("[ch17] screen = {:?}", screen.run());

    let mut post = Post::new();
    post.add_text("Rust 状态模式");
    assert_eq!(post.content(), "");
    post.request_review();
    assert_eq!(post.content(), "");
    post.approve();
    println!("[ch17] trait-object Post content = {:?}", post.content());

    let mut blog = BlogPost::new("枚举状态更直观");
    blog.request_review();
    println!(
        "[ch17] before approve visible = {:?}",
        blog.visible_content()
    );
    blog.approve();
    println!(
        "[ch17] after approve visible = {:?}",
        blog.visible_content()
    );

    let shapes = [
        Shape::Circle { radius: 2 },
        Shape::Rectangle {
            width: 3,
            height: 4,
        },
    ];
    println!(
        "[ch17] enum shapes areas = {:?}",
        shapes.iter().map(Shape::area).collect::<Vec<_>>()
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dyn_trait_object_screen_renders_mixed_types() {
        let screen = Screen {
            components: vec![
                Box::new(Button {
                    label: String::from("Go"),
                    width: 40,
                }),
                Box::new(SelectBox {
                    options: vec![String::from("a"), String::from("b")],
                }),
            ],
        };
        assert_eq!(
            screen.run(),
            vec!["[Button: Go (w=40)]", "[SelectBox: a/b]"]
        );
        let empty = Screen::default();
        assert!(empty.run().is_empty());
    }

    #[test]
    fn trait_object_state_pattern_transitions() {
        let mut post = Post::new();
        post.add_text("hello");
        assert_eq!(post.content(), "");

        post.request_review();
        assert_eq!(post.content(), "");
        post.approve();
        assert_eq!(post.content(), "hello");

        // 已发布后重复操作不改变内容。
        post.request_review();
        post.approve();
        assert_eq!(post.content(), "hello");
    }

    #[test]
    fn enum_state_machine_only_allows_valid_transitions() {
        let mut post = BlogPost::new("content");
        post.approve(); // 草稿不能直接通过
        assert_eq!(post.state, BlogState::Draft);
        assert_eq!(post.visible_content(), None);

        post.request_review();
        assert_eq!(post.state, BlogState::PendingReview);
        post.request_review(); // 幂等
        assert_eq!(post.state, BlogState::PendingReview);
        assert_eq!(post.visible_content(), None);

        post.approve();
        assert_eq!(post.state, BlogState::Published);
        assert_eq!(post.visible_content(), Some("content"));
    }

    #[test]
    fn enum_shapes_exhaustive_area() {
        assert_eq!(
            Shape::Rectangle {
                width: 3,
                height: 4
            }
            .area(),
            12
        );
        assert_eq!(Shape::Circle { radius: 2 }.area(), 12);
    }
}
