// T21 (docs/TORTURE.md): supertrait upcasts (single, multiple, to dyn Any), Any::downcast_ref/downcast_mut/Box::downcast, generic traits and generic helpers through vtables, TypeId, name collisions between traits
use std::any::{Any, TypeId};
use std::fmt::Debug;

trait Named { fn name(&self) -> String; fn id(&self) -> u32 { 0 } }
trait Labeled { fn name(&self) -> String; fn id(&self) -> u32 { 1000 } }
// two supertraits with the same method names, plus Any for downcasting
trait Widget: Named + Labeled + Any + Debug {
    fn draw(&self) -> String { format!("<{}|{}|{}>", Named::name(self), Labeled::name(self), self.kind()) }
    fn kind(&self) -> &'static str;
    fn grow(&mut self, by: u32);
}
trait Fancy: Widget { fn sparkle(&self) -> String { format!("*{}*", self.draw()) } }

#[derive(Debug, Clone, PartialEq)]
struct Button { label: String, w: u32 }
#[derive(Debug, Clone, PartialEq)]
struct Slider { min: i64, max: i64, at: i64 }
#[derive(Debug)]
struct Wrapper<T: Debug + 'static>(T);

impl Button { fn name(&self) -> String { format!("inherent {}", self.label) } }
impl Named for Button { fn name(&self) -> String { format!("named button {}", self.label) } fn id(&self) -> u32 { 1 } }
impl Labeled for Button { fn name(&self) -> String { format!("labeled button {}", self.label) } }
impl Widget for Button { fn kind(&self) -> &'static str { "button" } fn grow(&mut self, by: u32) { self.w += by; } }
impl Fancy for Button {}

impl Named for Slider { fn name(&self) -> String { format!("named slider {}..{}", self.min, self.max) } }
impl Labeled for Slider { fn name(&self) -> String { format!("labeled slider @{}", self.at) } fn id(&self) -> u32 { 2 } }
impl Widget for Slider {
    fn kind(&self) -> &'static str { "slider" }
    fn grow(&mut self, by: u32) { self.max += by as i64; self.at = self.at.clamp(self.min, self.max); }
    fn draw(&self) -> String { format!("[{}<{}<{}]", self.min, self.at, self.max) }
}
impl Fancy for Slider { fn sparkle(&self) -> String { format!("~{}~", Labeled::name(self)) } }

impl<T: Debug + 'static> Named for Wrapper<T> { fn name(&self) -> String { format!("wrapper of {}", std::any::type_name::<T>()) } }
impl<T: Debug + 'static> Labeled for Wrapper<T> { fn name(&self) -> String { format!("wrapped {:?}", self.0) } }
impl<T: Debug + 'static> Widget for Wrapper<T> { fn kind(&self) -> &'static str { "wrapper" } fn grow(&mut self, _: u32) {} }

// a generic trait: one vtable per instantiation
trait Store<T> { fn put(&mut self, t: T) -> usize; fn get(&self, i: usize) -> Option<&T>; fn describe(&self) -> String; }
#[derive(Default)]
struct VecStore<T> { items: Vec<T> }
impl<T: Debug> Store<T> for VecStore<T> {
    fn put(&mut self, t: T) -> usize { self.items.push(t); self.items.len() - 1 }
    fn get(&self, i: usize) -> Option<&T> { self.items.get(i) }
    fn describe(&self) -> String { format!("VecStore<{}> {:?}", std::any::type_name::<T>(), self.items) }
}
// one type implementing two instantiations: the methods' names collide across them
struct Both { n: u64, s: String }
impl Store<u64> for Both {
    fn put(&mut self, t: u64) -> usize { self.n = self.n.wrapping_add(t); 64 }
    fn get(&self, _: usize) -> Option<&u64> { Some(&self.n) }
    fn describe(&self) -> String { format!("Both as u64 store {}", self.n) }
}
impl Store<String> for Both {
    fn put(&mut self, t: String) -> usize { self.s.push_str(&t); self.s.len() }
    fn get(&self, _: usize) -> Option<&String> { Some(&self.s) }
    fn describe(&self) -> String { format!("Both as String store {:?}", self.s) }
}

// generic methods are not in the vtable (where Self: Sized); a dyn method calls a generic helper instead
trait Visitor {
    fn visit_dyn(&mut self, w: &dyn Widget) -> String;
    fn visit<W: Widget>(&mut self, w: &W) -> String where Self: Sized { format!("static {} {}", self.visit_dyn(w), TypeId::of::<W>() == TypeId::of::<Button>()) }
}
struct Count(u32);
fn helper<T: Any + ?Sized>(_t: &T) -> &'static str { std::any::type_name::<T>() }
impl Visitor for Count {
    fn visit_dyn(&mut self, w: &dyn Widget) -> String { self.0 += 1; format!("visit#{} {} {}", self.0, w.kind(), helper(w)) }
}

fn as_any(w: &dyn Widget) -> &dyn Any { w }
fn which(a: &dyn Any) -> String {
    if let Some(b) = a.downcast_ref::<Button>() { format!("a Button {:?}", b.label) }
    else if let Some(s) = a.downcast_ref::<Slider>() { format!("a Slider at {}", s.at) }
    else if a.is::<Wrapper<u8>>() { "a Wrapper<u8>".into() }
    else if a.is::<Wrapper<(u8,)>>() { "a Wrapper<(u8,)>".into() }
    else { "something else".into() }
}

fn main() {
    let mut ws: Vec<Box<dyn Widget>> = vec![
        Box::new(Button { label: "ok".into(), w: 10 }),
        Box::new(Slider { min: -5, max: 5, at: 9 }),
        Box::new(Wrapper(7u8)),
        Box::new(Wrapper((7u8,))),
        Box::new(Wrapper(String::from("w"))),
    ];
    for w in ws.iter_mut() { w.grow(3); }
    for (i, w) in ws.iter().enumerate() {
        let n: &dyn Named = &**w;      // upcast to the first supertrait
        let l: &dyn Labeled = &**w;    // and to the second, whose methods have the same names
        let a: &dyn Any = &**w;        // and to Any
        println!("{i}: draw {} | named {} id {} | labeled {} id {} | {} | {:?}", w.draw(), n.name(), n.id(), l.name(), l.id(), which(a), w);
        println!("   via fn {} type_id match {}", which(as_any(&**w)), a.type_id() == TypeId::of::<Button>());
    }
    // the inherent method and both trait methods of the same name
    let b = Button { label: "x".into(), w: 1 };
    println!("{} / {} / {} / {} / {}", b.name(), Named::name(&b), <Button as Labeled>::name(&b), Named::id(&b), Labeled::id(&b));

    // upcasts on owned boxes, then Box<dyn Any>::downcast
    let f: Box<dyn Fancy> = Box::new(Button { label: "fancy".into(), w: 2 });
    println!("fancy {} {}", f.sparkle(), f.draw());
    let w: Box<dyn Widget> = f;
    let n: Box<dyn Named> = w;
    println!("as named {} {}", n.name(), n.id());
    let f2: Box<dyn Fancy> = Box::new(Slider { min: 0, max: 1, at: 1 });
    println!("fancy slider {}", f2.sparkle());
    let any: Box<dyn Any> = f2;
    match any.downcast::<Button>() {
        Ok(_) => println!("wrong downcast"),
        Err(any) => match any.downcast::<Slider>() { Ok(s) => println!("downcast box {:?}", *s), Err(_) => println!("lost it") },
    }
    // downcast_mut through an upcast &mut
    let mut sl = Slider { min: 0, max: 10, at: 3 };
    {
        let wm: &mut dyn Widget = &mut sl;
        wm.grow(5);
        let am: &mut dyn Any = wm;
        if let Some(s) = am.downcast_mut::<Slider>() { s.at = 12; }
        println!("downcast_mut button {}", am.downcast_mut::<Button>().is_none());
    }
    println!("after downcast_mut {:?}", sl);
    // a chain of upcasts through references to references
    let fancy_ref: &dyn Fancy = &sl;
    let widget_ref: &dyn Widget = fancy_ref;
    let labeled_ref: &dyn Labeled = widget_ref;
    let any_ref: &dyn Any = widget_ref;
    println!("chain {} {} {} {}", fancy_ref.sparkle(), widget_ref.draw(), labeled_ref.name(), any_ref.downcast_ref::<Slider>().map(|s| s.at).unwrap_or(-1));
    println!("same object {}", std::ptr::addr_eq(fancy_ref as *const dyn Fancy, any_ref as *const dyn Any));

    // TypeId of generics and of references and of dyn
    let ids = [TypeId::of::<Wrapper<u8>>(), TypeId::of::<Wrapper<(u8,)>>(), TypeId::of::<Wrapper<u8>>(), TypeId::of::<&'static str>(),
        TypeId::of::<str>(), TypeId::of::<dyn Widget>(), TypeId::of::<dyn Fancy>(), TypeId::of::<Box<dyn Widget>>(), TypeId::of::<u64>(), TypeId::of::<i64>()];
    for (i, a) in ids.iter().enumerate() {
        let same: Vec<usize> = ids.iter().enumerate().filter(|(_, b)| a == *b).map(|(j, _)| j).collect();
        println!("typeid {i} equals {same:?}");
    }

    // generic trait objects: two instantiations of one trait, on two types
    let mut s1: Box<dyn Store<u64>> = Box::new(VecStore::<u64>::default());
    let mut s2: Box<dyn Store<String>> = Box::new(VecStore::<String>::default());
    let mut both = Both { n: u64::MAX - 1, s: String::new() };
    for i in 0..3u64 { s1.put(i * 0x1_0000_0001); s2.put(format!("s{i}")); }
    {
        let b64: &mut dyn Store<u64> = &mut both;
        println!("both u64 put {} get {:?}", b64.put(5), b64.get(0));
    }
    {
        let bs: &mut dyn Store<String> = &mut both;
        println!("both str put {} {} get {:?}", bs.put("ab".into()), bs.put("cd".into()), bs.get(9));
    }
    let stores64: [&dyn Store<u64>; 2] = [&*s1, &both];
    let stores_s: [&dyn Store<String>; 2] = [&*s2, &both];
    for s in stores64 { println!("{} / {:?}", s.describe(), s.get(1)); }
    for s in stores_s { println!("{} / {:?}", s.describe(), s.get(1)); }

    // generic methods: statically through the trait, dynamically through the vtable
    let mut c = Count(0);
    println!("{}", c.visit(&b));
    println!("{}", c.visit(&sl));
    for w in &ws { println!("{}", c.visit_dyn(&**w)); }
    let v: &mut dyn Visitor = &mut c;
    println!("{}", v.visit_dyn(&Wrapper(1.5f32)));
    // Option<Box<dyn Widget>> and comparing downcasts across a Vec
    ws.retain(|w| !(w.as_ref() as &dyn Any).is::<Wrapper<u8>>());
    let found: Vec<String> = ws.iter().filter_map(|w| (w.as_ref() as &dyn Any).downcast_ref::<Button>()).map(|b| format!("{b:?}")).collect();
    println!("left {} buttons {:?}", ws.len(), found);
    let opt: Option<Box<dyn Widget>> = ws.pop();
    println!("popped {:?}", opt.map(|w| w.draw()));
}
