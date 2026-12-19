//! # TRPL 第 5 章 · 使用结构体组织相关联的数据
//!
//! **对应阅读**：[使用结构体组织相关联的数据](https://kaisery.github.io/trpl-zh-cn/ch05-00-structs.html)
//!
//! ## 先带走这三件事
//!
//! 1. `struct` 定义字段；`impl` 块里放**关联函数**（无 `self`，如 `new`）与**方法**（`&self` / `&mut self` / `self`）。
//! 2. `#[derive(Debug)]` 才能 `{:?}` / `{:#?}` 打印；这是第 10 章 trait 的第一次实用登场。
//! 3. 更新语法 `..other` 可能**移动** `other` 里未实现 `Copy` 的字段（如 `String`），之后不能再用整体 `other`。
//!
//! ## 代码地图
//!
//! - [`User`]：命名字段结构体 + `impl` 方法 + 更新语法。
//! - [`Color`]：元组结构体（字段没有名字，用 `self.0` 访问）。
//! - [`AlwaysEqual`]：单元结构体（不占字段，可派生 trait）。
//! - [`Rectangle`]：`area`（只读借用）、`can_hold`（两个借用）、`square`（关联函数）。
//!
//! ## 常见坑
//!
//! - 方法签名写 `&self` 还是 `self`？只想读就用 `&self`；需要修改用 `&mut self`；要把资源转移走才用 `self`。
//! - 元组结构体和元组的区别：`struct Color(u8, u8, u8);` 是**独立类型**，不是 `(u8, u8, u8)`。
//! - 没有字段的结构体、空结构体、元组结构体都是“字段布局”的不同写法，方法规则完全一样。
//!
//! ## 运行
//!
//! `cargo run --bin tour -- 05`；测试：`cargo test trpl::ch05_structs`

/// 用户结构体。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct User {
    /// 用户名。
    pub username: String,
    /// 邮箱。
    pub email: String,
    /// 是否已激活。
    pub active: bool,
    /// 登录次数。
    pub sign_in_count: u64,
}

impl User {
    /// 关联函数（没有 `self`）：创建用户。
    pub fn new(username: &str, email: &str) -> Self {
        Self {
            username: username.to_owned(),
            email: email.to_owned(),
            active: true,
            sign_in_count: 1,
        }
    }

    /// 只读方法：借用 `&self`，不消耗所有权。
    pub fn display_name(&self) -> String {
        format!("{} <{}>", self.username, self.email)
    }

    /// 可变借用：修改自己的字段。
    pub fn rename(&mut self, new_name: &str) {
        self.username.clear();
        self.username.push_str(new_name);
    }

    /// 消耗 `self`：把内部 `String` 取出来，之后原来的 `User` 不能再使用。
    pub fn into_email(self) -> String {
        self.email
    }
}

/// 元组结构体：字段有位置没有名字。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Color(pub u8, pub u8, pub u8);

impl Color {
    /// 关联函数构造。
    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self(r, g, b)
    }

    /// 转成 `#rrggbb` 字符串。
    pub fn to_hex(self) -> String {
        format!("#{:02x}{:02x}{:02x}", self.0, self.1, self.2)
    }
}

/// 单元结构体：没有字段，但可以有方法与 trait 实现。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AlwaysEqual;

impl AlwaysEqual {
    /// 固定描述，演示单元结构体同样可以有 `impl`。
    pub fn describe(&self) -> &'static str {
        "zero-sized unit struct"
    }
}

/// 矩形。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Rectangle {
    /// 宽。
    pub width: u32,
    /// 高。
    pub height: u32,
}

impl Rectangle {
    /// 关联函数：构造正方形。
    pub const fn square(size: u32) -> Self {
        Self {
            width: size,
            height: size,
        }
    }

    /// 只读方法：面积。
    pub const fn area(&self) -> u32 {
        self.width * self.height
    }

    /// 判断 `self` 能否完全容纳 `other`（借用两个矩形，不取得所有权）。
    pub const fn can_hold(&self, other: &Rectangle) -> bool {
        self.width >= other.width && self.height >= other.height
    }

    /// 返回一个放大后的新矩形：因为 `Rectangle: Copy`，`*self` 是复制而不是移动。
    pub const fn scaled(self, factor: u32) -> Self {
        Self {
            width: self.width * factor,
            height: self.height * factor,
        }
    }
}

/// 结构体更新语法：从 `base` 克隆一份再覆盖字段，避免 `base` 被移动。
pub fn updated_user(base: &User, email: &str) -> User {
    User {
        email: email.to_owned(),
        active: false,
        ..base.clone()
    }
}

/// 演示。
pub fn demo() {
    let mut user = User::new("alice", "alice@example.com");
    println!("[ch05] user = {user:?}");
    println!("[ch05] display_name = {}", user.display_name());
    user.rename("alice-dev");
    println!("[ch05] renamed = {:?}", user.username);

    let updated = updated_user(&user, "new@example.com");
    println!(
        "[ch05] updated = {} active={}",
        updated.display_name(),
        updated.active
    );

    let c = Color::rgb(255, 128, 0);
    println!("[ch05] color.0 = {}, hex = {}", c.0, c.to_hex());
    let unit = AlwaysEqual;
    println!(
        "[ch05] unit = {} (size = {})",
        unit.describe(),
        std::mem::size_of::<AlwaysEqual>()
    );

    let rect = Rectangle {
        width: 30,
        height: 50,
    };
    let square = Rectangle::square(25);
    println!(
        "[ch05] rect area = {}，能放下 square? {}",
        rect.area(),
        rect.can_hold(&square)
    );
    println!("[ch05] scaled x2 = {:?}", rect.scaled(2));
    println!(
        "[ch05] into_email -> {}",
        User::new("bob", "bob@example.com").into_email()
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn methods_read_and_mutate() {
        let mut user = User::new("alice", "a@example.com");
        assert_eq!(user.display_name(), "alice <a@example.com>");
        user.rename("bob");
        assert_eq!(user.username, "bob");
        assert_eq!(user.email, "a@example.com");
    }

    #[test]
    fn into_email_consumes_user_fields() {
        let user = User::new("alice", "a@example.com");
        let email = user.into_email();
        assert_eq!(email, "a@example.com");
        // user 已被消耗，下面这行会 E0382：
        // println!("{}", user.username);
    }

    #[test]
    fn update_syntax_does_not_move_when_base_is_cloned() {
        let base = User::new("alice", "a@example.com");
        let updated = updated_user(&base, "b@example.com");
        assert_eq!(base.email, "a@example.com"); // base.clone() 后 base 仍完整可用
        assert_eq!(updated.email, "b@example.com");
        assert_eq!(updated.username, "alice");
        assert!(!updated.active);
        assert_eq!(updated.sign_in_count, base.sign_in_count);
    }

    #[test]
    fn tuple_struct_is_distinct_type() {
        let color = Color(1, 2, 3);
        assert_eq!(color.to_hex(), "#010203");
        assert_eq!(Color::rgb(16, 32, 255).to_hex(), "#1020ff");
        let (r, g, b) = (color.0, color.1, color.2);
        assert_eq!((r, g, b), (1, 2, 3));
    }

    #[test]
    fn rectangle_geometry() {
        let house = Rectangle {
            width: 30,
            height: 50,
        };
        let square = Rectangle::square(25);
        assert_eq!(house.area(), 1500);
        assert!(house.can_hold(&square));
        assert!(!square.can_hold(&house));
        assert_eq!(
            house.scaled(2),
            Rectangle {
                width: 60,
                height: 100
            }
        );
    }

    #[test]
    fn unit_struct_is_zero_sized() {
        let unit = AlwaysEqual;
        assert_eq!(std::mem::size_of_val(&unit), 0);
        assert_eq!(unit.describe(), "zero-sized unit struct");
    }
}
