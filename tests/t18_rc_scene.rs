// T18 (docs/TORTURE.md): Rc<RefCell<Vec<Box<dyn Shape>>>> with Weak back-links; mutate through one alias, read through another, log drops
use std::cell::{Cell, RefCell};
use std::fmt;
use std::rc::{Rc, Weak};

thread_local! { static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) }; }
fn log(s: String) { LOG.with(|l| l.borrow_mut().push(s)); }
fn flush(when: &str) {
    let lines = LOG.with(|l| std::mem::take(&mut *l.borrow_mut()));
    println!("[{when}] {}", if lines.is_empty() { "-".to_string() } else { lines.join(", ") });
}

type Shapes = Rc<RefCell<Vec<Box<dyn Shape>>>>;

trait Shape: fmt::Debug {
    fn name(&self) -> String;
    fn area(&self) -> f64;
    fn scale(&mut self, k: f64);
    // the layer the shape belongs to, through its back-link
    fn owner(&self) -> Option<Rc<Layer>>;
    fn set_owner(&mut self, l: &Rc<Layer>);
}

#[derive(Debug)]
struct Circle { id: u32, r: f64, owner: Weak<Layer> }
#[derive(Debug)]
struct Rect { id: u32, w: f64, h: f64, owner: Weak<Layer>, hits: Cell<u32> }
#[derive(Debug)]
struct Group { id: u32, inner: Shapes, owner: Weak<Layer> }

impl Shape for Circle {
    fn name(&self) -> String { format!("circle{}", self.id) }
    fn area(&self) -> f64 { 3.0 * self.r * self.r }
    fn scale(&mut self, k: f64) { self.r *= k; }
    fn owner(&self) -> Option<Rc<Layer>> { self.owner.upgrade() }
    fn set_owner(&mut self, l: &Rc<Layer>) { self.owner = Rc::downgrade(l); }
}
impl Shape for Rect {
    fn name(&self) -> String { self.hits.set(self.hits.get() + 1); format!("rect{}({} hits)", self.id, self.hits.get()) }
    fn area(&self) -> f64 { self.w * self.h }
    fn scale(&mut self, k: f64) { self.w *= k; self.h *= k * k; }
    fn owner(&self) -> Option<Rc<Layer>> { self.owner.upgrade() }
    fn set_owner(&mut self, l: &Rc<Layer>) { self.owner = Rc::downgrade(l); }
}
impl Shape for Group {
    fn name(&self) -> String { format!("group{}[{}]", self.id, self.inner.borrow().iter().map(|s| s.name()).collect::<Vec<_>>().join(" ")) }
    fn area(&self) -> f64 { self.inner.borrow().iter().map(|s| s.area()).sum() }
    fn scale(&mut self, k: f64) { for s in self.inner.borrow_mut().iter_mut() { s.scale(k); } }
    fn owner(&self) -> Option<Rc<Layer>> { self.owner.upgrade() }
    fn set_owner(&mut self, l: &Rc<Layer>) { self.owner = Rc::downgrade(l); }
}
impl Drop for Circle { fn drop(&mut self) { log(format!("drop circle{} r={}", self.id, self.r)); } }
impl Drop for Rect { fn drop(&mut self) { log(format!("drop rect{} {}x{}", self.id, self.w, self.h)); } }
impl Drop for Group {
    fn drop(&mut self) { log(format!("drop group{} (inner strong {})", self.id, Rc::strong_count(&self.inner))); }
}

#[derive(Debug)]
struct Layer {
    name: String,
    shapes: Shapes,
    parent: RefCell<Weak<Layer>>,
    children: RefCell<Vec<Rc<Layer>>>,
}
impl Drop for Layer {
    fn drop(&mut self) {
        log(format!("drop layer {} ({} shapes, parent alive {})", self.name, self.shapes.borrow().len(), self.parent.borrow().upgrade().is_some()));
    }
}

fn layer(name: &str) -> Rc<Layer> {
    Rc::new(Layer { name: name.into(), shapes: Rc::new(RefCell::new(Vec::new())), parent: RefCell::new(Weak::new()), children: RefCell::new(Vec::new()) })
}
fn adopt(parent: &Rc<Layer>, child: &Rc<Layer>) {
    *child.parent.borrow_mut() = Rc::downgrade(parent);
    parent.children.borrow_mut().push(Rc::clone(child));
}
fn add(l: &Rc<Layer>, mut s: Box<dyn Shape>) {
    s.set_owner(l);
    l.shapes.borrow_mut().push(s);
}
fn path(l: &Rc<Layer>) -> String {
    match l.parent.borrow().upgrade() { Some(p) => format!("{}/{}", path(&p), l.name), None => l.name.clone() }
}
fn report(tag: &str, shapes: &Shapes) {
    let v = shapes.borrow();
    let names: Vec<String> = v.iter().map(|s| {
        let owner = s.owner().map(|o| path(&o)).unwrap_or_else(|| "<gone>".into());
        format!("{}@{}={}", s.name(), owner, s.area())
    }).collect();
    println!("{tag}: {} shapes, strong {} weak {}: {}", v.len(), Rc::strong_count(shapes), Rc::weak_count(shapes), names.join("; "));
}
fn counts(tag: &str, l: &Rc<Layer>) {
    println!("{tag}: layer {} strong {} weak {}", l.name, Rc::strong_count(l), Rc::weak_count(l));
}

fn main() {
    let root = layer("root");
    let fg = layer("fg");
    let bg = layer("bg");
    adopt(&root, &fg);
    adopt(&root, &bg);
    counts("start", &root);
    counts("start", &fg);

    add(&fg, Box::new(Circle { id: 1, r: 1.5, owner: Weak::new() }));
    add(&fg, Box::new(Rect { id: 2, w: 2.0, h: 3.0, owner: Weak::new(), hits: Cell::new(0) }));
    let inner: Shapes = Rc::new(RefCell::new(vec![
        Box::new(Circle { id: 4, r: 0.5, owner: Weak::new() }) as Box<dyn Shape>,
        Box::new(Rect { id: 5, w: 1.0, h: 1.0, owner: Weak::new(), hits: Cell::new(0) }),
    ]));
    for s in inner.borrow_mut().iter_mut() { s.set_owner(&bg); }
    add(&bg, Box::new(Group { id: 3, inner: Rc::clone(&inner), owner: Weak::new() }));
    add(&bg, Box::new(Circle { id: 6, r: 2.0, owner: Weak::new() }));
    counts("filled", &fg);
    counts("filled", &bg);

    // two aliases of the same Vec: mutate through one, read through the other
    let alias_a = Rc::clone(&fg.shapes);
    let alias_b = Rc::clone(&fg.shapes);
    report("fg via layer", &fg.shapes);
    alias_a.borrow_mut()[0].scale(2.0);
    alias_a.borrow_mut().push(Box::new(Circle { id: 7, r: 0.25, owner: Rc::downgrade(&bg) }));
    report("fg via alias_b", &alias_b);
    // the inner group's Vec is shared between the Group shape and `inner`
    inner.borrow_mut()[1].scale(3.0);
    inner.borrow_mut().push(Box::new(Rect { id: 8, w: 0.5, h: 4.0, owner: Rc::downgrade(&fg), hits: Cell::new(10) }));
    report("bg", &bg.shapes);
    report("inner", &inner);
    bg.shapes.borrow_mut()[0].scale(0.5);
    report("inner after group scale", &inner);

    // borrows: shared while shared, exclusive refused while any borrow is live
    {
        let r1 = alias_a.borrow();
        let r2 = alias_b.borrow();
        println!("two shared borrows {} {} try_mut {}", r1.len(), r2.len(), fg.shapes.try_borrow_mut().is_err());
    }
    {
        let mut w = alias_b.borrow_mut();
        println!("exclusive held: try {} {}", alias_a.try_borrow().is_err(), fg.shapes.try_borrow_mut().is_err());
        w.swap(0, 2);
        let s = w.remove(1);
        println!("removed {} area {}", s.name(), s.area());
        drop(s);
        flush("after remove");
    }
    report("fg after swap/remove", &alias_a);
    println!("get_mut on shared vec {}", Rc::get_mut(&mut alias_a.clone()).is_none());

    // Weak back-links: the owner disappears when its last strong reference goes
    let orphan = layer("orphan");
    add(&orphan, Box::new(Circle { id: 9, r: 1.0, owner: Weak::new() }));
    let orphan_shapes = Rc::clone(&orphan.shapes);
    let w = Rc::downgrade(&orphan);
    println!("orphan before: upgrade {} strong {} weak {}", w.upgrade().is_some(), w.strong_count(), w.weak_count());
    drop(orphan);
    flush("after drop orphan");
    println!("orphan after: upgrade {} strong {} weak {}", w.upgrade().is_some(), w.strong_count(), w.weak_count());
    report("orphan shapes", &orphan_shapes);
    // moving the shape into a live layer re-links it
    let moved = orphan_shapes.borrow_mut().pop().unwrap();
    add(&fg, moved);
    report("fg with adopted", &fg.shapes);
    drop(orphan_shapes);
    flush("after drop orphan shapes");

    // Rc::try_unwrap fails while aliased, succeeds after
    let solo: Shapes = Rc::new(RefCell::new(vec![Box::new(Circle { id: 10, r: 3.0, owner: Weak::new() }) as Box<dyn Shape>]));
    let solo2 = Rc::clone(&solo);
    let solo = match Rc::try_unwrap(solo) { Ok(_) => unreachable!(), Err(back) => { println!("try_unwrap refused, strong {}", Rc::strong_count(&back)); back } };
    drop(solo2);
    let v = Rc::try_unwrap(solo).map(|c| c.into_inner()).unwrap();
    println!("unwrapped {} shapes: {:?}", v.len(), v[0].area());
    drop(v);
    flush("after drop unwrapped");

    // a cycle through Weak does not leak: dropping the root's strong count frees children first in field order
    let fg_weak = Rc::downgrade(&fg);
    println!("paths {} {}", path(&fg), path(&bg));
    drop(alias_a);
    drop(alias_b);
    drop(fg);
    flush("after drop fg handle");
    counts("fg via root", &root.children.borrow()[0]);
    drop(bg);
    root.children.borrow_mut().retain(|c| c.name != "fg");
    flush("after retain");
    println!("fg weak upgrade {}", fg_weak.upgrade().is_some());
    report("inner after fg gone", &inner);
    drop(root);
    flush("after drop root");
    report("inner last", &inner);
    drop(inner);
    flush("end");
}
