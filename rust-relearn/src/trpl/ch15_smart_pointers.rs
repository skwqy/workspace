//! # TRPL 第 15 章 · 智能指针
//!
//! **对应阅读**：[智能指针](https://kaisery.github.io/trpl-zh-cn/ch15-00-smart-pointers.html)
//!
//! ## 先带走这三件事
//!
//! 1. `Box<T>`：把值放到堆上，适合**递归类型**、大对象转移所有权、trait object（`Box<dyn Trait>`）。
//! 2. `Rc<T>`：**单线程**引用计数共享所有权；`Rc::clone` 只增计数，不复制数据；`Weak<T>` 打破循环引用。
//! 3. `RefCell<T>`：**单线程内部可变性**，把借用检查从编译期推迟到运行期：`borrow()` / `borrow_mut()`。
//!    同时存在两个可变借用会在运行时 panic；跨 `.await` 持有 `RefCell` guard 很危险。
//!
//! ## 代码地图
//!
//! - [`List`]：`Box` 打破递归类型无限大小（下面有 `compile_fail,E0072` 对照）。
//! - [`MyBox`]：手写 `Deref` / `DerefMut`，理解 `&MyBox<String>` 如何被自动解引用成 `&str`。
//! - [`DropLog`] / [`Tracked`]：观察 `Drop` 的调用顺序；`let _ = ...` 会立刻丢弃。
//! - [`SharedList`]：`Rc` 共享链表，观察 `strong_count`。
//! - [`Node`]：`Rc<RefCell<Vec<Rc<Node>>>>` + `Weak<Node>` 双向树，演示 `Weak` 不增加强计数。
//! - [`normalize_cow`]：`Cow<'a, str>` 能借用就不复制，需要修改才 `to_owned()`。
//!
//! ## 常见坑
//!
//! - `Rc` 不是 `Send`/`Sync`：不能跨线程。跨线程共享用第 16 章的 `Arc<Mutex<T>>`。
//! - `Rc` 循环引用会泄漏（安全但浪费内存）；用 `Weak` 表示“父/子”中不拥有所有权的一边。
//! - `RefCell` 的借用是动态的：`borrow()` 的 guard 还活着时再 `borrow_mut()` 会 panic，而不是编译错误。
//! - `Deref` 强制转换只对引用生效；`*boxed` 解引用后不能移动出非 `Copy` 值（`Box` 本身也遵循所有权规则）。
//!
//! ## 运行
//!
//! `cargo run --bin tour -- 15`；测试：`cargo test trpl::ch15_smart_pointers`
//!
//! ## `Box` 为什么能打破递归
//!
//! ```compile_fail,E0072
//! enum BadList {
//!     Cons(i32, BadList), // 错误：递归类型大小无限
//!     Nil,
//! }
//! ```

use std::borrow::Cow;
use std::cell::RefCell;
use std::fmt;
use std::ops::{Deref, DerefMut};
use std::rc::{Rc, Weak};

/// `Box` 递归链表。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum List {
    /// 节点头 + 指向剩余链表的 Box。
    Cons(i32, Box<List>),
    /// 空链表。
    Nil,
}

impl List {
    /// 从切片构造链表（保持顺序）。
    pub fn from_slice(values: &[i32]) -> Self {
        let mut list = List::Nil;
        for &value in values.iter().rev() {
            list = List::Cons(value, Box::new(list));
        }
        list
    }

    /// 求和。
    pub fn sum(&self) -> i32 {
        match self {
            List::Cons(value, next) => value + next.sum(),
            List::Nil => 0,
        }
    }

    /// 长度。
    pub fn len(&self) -> usize {
        match self {
            List::Cons(_, next) => 1 + next.len(),
            List::Nil => 0,
        }
    }

    /// 是否为空（与 `len` 配套，避免 clippy 提醒）。
    pub fn is_empty(&self) -> bool {
        matches!(self, List::Nil)
    }
}

/// 手写的 `Box` 风格包装器：演示 `Deref` / `DerefMut`。
#[derive(Debug, PartialEq, Eq)]
pub struct MyBox<T>(T);

impl<T> MyBox<T> {
    /// 包装值。
    pub const fn new(value: T) -> Self {
        Self(value)
    }

    /// 取出内部值。
    pub fn into_inner(self) -> T {
        self.0
    }
}

impl<T> Deref for MyBox<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.0
    }
}

impl<T> DerefMut for MyBox<T> {
    fn deref_mut(&mut self) -> &mut T {
        &mut self.0
    }
}

impl<T: fmt::Display> fmt::Display for MyBox<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        // `**self`：先解引用 `&MyBox<T>` 得到 `MyBox<T>`，再通过 `Deref` 得到 `T` 的位置；
        // 格式化宏会自动借用它，不需要再手写 `&`。
        write!(f, "MyBox({})", **self)
    }
}

fn greet_str(name: &str) -> String {
    format!("hello, {name}")
}

/// 通过解引用强制转换，`&MyBox<String>` 可以直接当 `&str` 用。
pub fn greet_from_mybox(name: &MyBox<String>) -> String {
    // 编译器按 Deref 链找：&MyBox<String> -> &String -> &str
    greet_str(name)
}

/// 丢弃日志：`Tracked` 被丢弃时把名字记进共享 Vec。
#[derive(Clone, Debug)]
pub struct DropLog {
    entries: Rc<RefCell<Vec<&'static str>>>,
}

impl DropLog {
    /// 新建空日志。
    pub fn new() -> Self {
        Self {
            entries: Rc::new(RefCell::new(Vec::new())),
        }
    }

    /// 创建一个被追踪的值；它离开作用域时会在日志里留下 `name`。
    pub fn tracked(&self, name: &'static str) -> Tracked {
        Tracked {
            name,
            log: self.clone(),
        }
    }

    /// 读取已记录的丢弃顺序。
    pub fn entries(&self) -> Vec<&'static str> {
        self.entries.borrow().clone()
    }
}

impl Default for DropLog {
    fn default() -> Self {
        Self::new()
    }
}

/// 被追踪的值：Drop 时记录自己的名字。
#[derive(Debug)]
pub struct Tracked {
    name: &'static str,
    log: DropLog,
}

impl Drop for Tracked {
    fn drop(&mut self) {
        self.log.entries.borrow_mut().push(self.name);
    }
}

/// 观察 Drop 顺序：变量按**声明顺序逆序**丢弃；`let _` 会立刻丢弃。
pub fn drop_order_demo() -> Vec<&'static str> {
    let log = DropLog::new();
    {
        let _a = log.tracked("a");
        let _b = log.tracked("b");
        // `let _ = ...` 不绑定变量，值在语句结束时就丢弃。
        let _ = log.tracked("immediate");
        let _c = log.tracked("c");
        assert_eq!(log.entries(), vec!["immediate"]);
    }
    log.entries()
}

/// `Rc` 共享链表。
#[derive(Debug)]
pub enum SharedList {
    /// 节点共享尾部。
    Cons(i32, Rc<SharedList>),
    /// 空。
    Nil,
}

/// 让两个列表共享同一段尾部：`b` 克隆 `a` 的 `Rc`，只增加计数，不复制数据。
pub fn shared_list_demo() -> (String, usize) {
    let a = Rc::new(SharedList::Cons(
        5,
        Rc::new(SharedList::Cons(10, Rc::new(SharedList::Nil))),
    ));
    let b = SharedList::Cons(3, Rc::clone(&a));
    let c = SharedList::Cons(4, Rc::clone(&a));
    let counts = Rc::strong_count(&a);
    // b 和 c 都借用了 a；a 自己还持有一个，所以是 3。
    let _ = &b;
    let _ = &c;
    (format!("{b:?} / {c:?}"), counts)
}

/// 用 `Rc<RefCell<Vec<String>>>` 共享可变 Vec（单线程）。
#[derive(Clone, Debug)]
pub struct SharedLog {
    items: Rc<RefCell<Vec<String>>>,
}

impl SharedLog {
    /// 新建空日志。
    pub fn new() -> Self {
        Self {
            items: Rc::new(RefCell::new(Vec::new())),
        }
    }

    /// 追加一项。
    pub fn push(&self, item: &str) {
        self.items.borrow_mut().push(item.to_owned());
    }

    /// 读取当前一项的快照（`try_borrow` 演示运行期借用错误）。
    pub fn snapshot(&self) -> Vec<String> {
        self.items.borrow().clone()
    }

    /// 尝试追加：如果此刻有不可变借用还在，返回 `Err` 而不是 panic。
    pub fn try_push(&self, item: &str) -> Result<(), String> {
        let mut items = self.items.try_borrow_mut().map_err(|err| err.to_string())?;
        items.push(item.to_owned());
        Ok(())
    }
}

impl Default for SharedLog {
    fn default() -> Self {
        Self::new()
    }
}

/// 双向树节点：`children` 拥有子节点，`parent` 用 `Weak` 反向引用。
pub struct Node {
    /// 节点值。
    pub value: i32,
    /// 弱引用父节点（不增加父节点的强计数）。
    pub parent: RefCell<Weak<Node>>,
    /// 强引用子节点。
    pub children: RefCell<Vec<Rc<Node>>>,
}

impl Node {
    /// 创建独立节点。
    pub fn new(value: i32) -> Rc<Node> {
        Rc::new(Node {
            value,
            parent: RefCell::new(Weak::new()),
            children: RefCell::new(Vec::new()),
        })
    }

    /// 给 `parent` 添加子节点，并设置子节点的 `Weak` 父引用。
    pub fn add_child(parent: &Rc<Node>, value: i32) -> Rc<Node> {
        let child = Node::new(value);
        *child.parent.borrow_mut() = Rc::downgrade(parent);
        parent.children.borrow_mut().push(Rc::clone(&child));
        child
    }

    /// 通过 `Weak::upgrade` 读取父节点值。
    pub fn parent_value(node: &Rc<Node>) -> Option<i32> {
        node.parent.borrow().upgrade().map(|parent| parent.value)
    }
}

/// `Cow` 演示：含大写字母时拥有一个小写副本；否则直接借用原 `&str`。
pub fn normalize_cow(input: &str) -> Cow<'_, str> {
    if input.chars().any(|ch| ch.is_uppercase()) {
        Cow::Owned(input.to_lowercase())
    } else {
        Cow::Borrowed(input)
    }
}

/// 演示。
pub fn demo() {
    let list = List::from_slice(&[1, 2, 3, 4]);
    println!(
        "[ch15] Box list = {list:?}，len={}，sum={}",
        list.len(),
        list.sum()
    );
    println!("[ch15] List::Nil.is_empty() = {}", List::Nil.is_empty());

    let name = MyBox::new(String::from("Rust"));
    println!("[ch15] greet_from_mybox = {}", greet_from_mybox(&name));
    let mut boxed_number = MyBox::new(41);
    *boxed_number += 1;
    let displayed = format!("{boxed_number}");
    let inner = boxed_number.into_inner();
    println!("[ch15] MyBox display = {displayed}, inner = {inner}");

    println!("[ch15] drop order = {:?}", drop_order_demo());
    let (lists, count) = shared_list_demo();
    println!("[ch15] shared lists = {lists}，strong_count={count}");

    let log = SharedLog::new();
    let log2 = log.clone();
    log.push("from original");
    log2.push("from clone");
    println!("[ch15] SharedLog = {:?}", log.snapshot());

    let root = Node::new(1);
    let child = Node::add_child(&root, 2);
    println!(
        "[ch15] tree child.parent = {:?}，parent strong_count = {}",
        Node::parent_value(&child),
        Rc::strong_count(&root)
    );
    root.children.borrow_mut().clear(); // 先释放父节点对子节点的强引用
    println!(
        "[ch15] parent strong_count={}，weak_count={}",
        Rc::strong_count(&root),
        Rc::weak_count(&root)
    );
    drop(child);
    println!(
        "[ch15] after child dropped，weak_count={}",
        Rc::weak_count(&root)
    );

    println!(
        "[ch15] normalize_cow(\"Rust\") = {:?}",
        normalize_cow("Rust")
    );
    println!(
        "[ch15] normalize_cow(\"rust\") = {:?}",
        normalize_cow("rust")
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn boxed_recursive_list() {
        let list = List::from_slice(&[1, 2, 3, 4]);
        assert_eq!(list.len(), 4);
        assert_eq!(list.sum(), 10);
        assert!(List::Nil.is_empty());
        assert!(!list.is_empty());
        assert_eq!(List::from_slice(&[]), List::Nil);
    }

    #[test]
    fn deref_coercion_and_deref_mut() {
        let name = MyBox::new(String::from("Rust"));
        assert_eq!(greet_from_mybox(&name), "hello, Rust");
        assert_eq!(&*name, "Rust");
        let mut boxed = MyBox::new(41);
        *boxed += 1;
        assert_eq!(boxed.to_string(), "MyBox(42)");
        assert_eq!(boxed.into_inner(), 42);
    }

    #[test]
    fn drop_order_is_reverse_declaration_and_underscore_is_immediate() {
        assert_eq!(drop_order_demo(), vec!["immediate", "c", "b", "a"]);
    }

    #[test]
    fn rc_clone_shares_and_weak_does_not_own() {
        let (text, count) = shared_list_demo();
        assert_eq!(count, 3);
        assert!(text.contains("Cons(3"));

        let root = Node::new(1);
        let child = Node::add_child(&root, 2);
        assert_eq!(Node::parent_value(&child), Some(1));
        assert_eq!(Rc::strong_count(&root), 1);
        assert_eq!(Rc::weak_count(&root), 1);
        assert!(Rc::ptr_eq(&root, &child.parent.borrow().upgrade().unwrap()));
        root.children.borrow_mut().clear(); // 父节点不再强引用 child
        drop(child);
        assert_eq!(Rc::weak_count(&root), 0);
        assert_eq!(Rc::strong_count(&root), 1);
    }

    #[test]
    fn refcell_shared_mutation_and_try_borrow() {
        let log = SharedLog::new();
        let clone = log.clone();
        log.push("a");
        clone.push("b");
        assert_eq!(log.snapshot(), vec!["a", "b"]);

        let guard = log.items.borrow();
        assert!(log.try_push("c").is_err());
        drop(guard);
        assert!(log.try_push("c").is_ok());
        assert_eq!(log.snapshot(), vec!["a", "b", "c"]);
    }

    #[test]
    #[should_panic(expected = "already")]
    fn double_mutable_borrow_panics_at_runtime() {
        let cell = RefCell::new(String::from("x"));
        let _first = cell.borrow_mut();
        let _second = cell.borrow_mut(); // 编译期允许，运行期 panic
    }

    #[test]
    fn cow_borrows_when_possible() {
        let borrowed = normalize_cow("rust");
        assert!(matches!(borrowed, Cow::Borrowed("rust")));

        let owned = normalize_cow("Rust");
        assert!(matches!(owned, Cow::Owned(_)));
        assert_eq!(owned, "rust");
    }
}
