use std::collections::HashMap; use std::fmt; use std::ops::{Add, Index, IndexMut, Mul, Neg, AddAssign, Deref};
trait Animal { fn name(&self) -> String; fn legs(&self) -> u32 { 4 } fn noise(&mut self) -> &str; }
trait Loud: Animal { fn shout(&self) -> String { self.name().to_uppercase() } }
struct Dog { n: u32 } struct Bird; struct Wrap(i32);
impl Animal for Dog { fn name(&self) -> String { format!("dog{}", self.n) } fn noise(&mut self) -> &str { self.n += 1; "woof" } }
impl Animal for Bird { fn name(&self) -> String { "bird".into() } fn legs(&self) -> u32 { 2 } fn noise(&mut self) -> &str { "tweet" } }
impl Animal for Wrap { fn name(&self) -> String { format!("w{}", self.0) } fn noise(&mut self) -> &str { self.0 *= 2; "w" } }
impl Loud for Dog {} impl Loud for Wrap {}
#[derive(Clone, Copy, PartialEq, Debug)] struct V2 { x: f64, y: f64 }
impl Add for V2 { type Output = V2; fn add(self, o: V2) -> V2 { V2 { x: self.x + o.x, y: self.y + o.y } } }
impl Mul<f64> for V2 { type Output = V2; fn mul(self, k: f64) -> V2 { V2 { x: self.x * k, y: self.y * k } } }
impl Neg for V2 { type Output = V2; fn neg(self) -> V2 { V2 { x: -self.x, y: -self.y } } }
impl AddAssign for V2 { fn add_assign(&mut self, o: V2) { self.x += o.x; self.y += o.y } }
impl fmt::Display for V2 { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "<{}, {}>", self.x, self.y) } }
struct Grid { w: usize, d: Vec<i32> }
impl Index<(usize, usize)> for Grid { type Output = i32; fn index(&self, (x, y): (usize, usize)) -> &i32 { &self.d[y * self.w + x] } }
impl IndexMut<(usize, usize)> for Grid { fn index_mut(&mut self, (x, y): (usize, usize)) -> &mut i32 { &mut self.d[y * self.w + x] } }
struct Stack<T> { items: Vec<T> }
impl<T: Clone + fmt::Debug> Stack<T> { fn new() -> Self { Stack { items: Vec::new() } } fn push(&mut self, t: T) -> &mut Self { self.items.push(t); self } fn peek(&self) -> Option<&T> { self.items.last() } fn pop(&mut self) -> Option<T> { self.items.pop() } }
impl<T> Deref for Stack<T> { type Target = [T]; fn deref(&self) -> &[T] { &self.items } }
struct Fib { a: u32, b: u32 } impl Iterator for Fib { type Item = u32; fn next(&mut self) -> Option<u32> { let r = self.a; self.a = self.b; self.b += r; Some(r) } }
fn apply<F: Fn(i32) -> i32>(f: F, n: i32) -> i32 { f(f(n)) } fn boxed(k: i32) -> Box<dyn Fn(i32) -> i32> { Box::new(move |x| x * k) }
fn once(f: Box<dyn FnOnce() -> String>) -> String { f() } fn run(f: &mut dyn FnMut(i32)) { f(1); f(2) } fn double(x: i32) -> i32 { x * 2 }
fn largest<T: PartialOrd + Copy>(v: &[T]) -> T { let mut m = v[0]; for &x in v { if x > m { m = x } } m }
fn describe(a: &dyn Animal) -> String { format!("{} {}", a.name(), a.legs()) }
fn main() {
    let mut zoo: Vec<Box<dyn Animal>> = vec![Box::new(Dog { n: 1 }), Box::new(Bird), Box::new(Wrap(21))];
    for a in zoo.iter_mut() { let s = a.noise().to_string(); println!("{} {s} {}", a.name(), a.legs()) } for a in &zoo { println!("{}", describe(a.as_ref())) }
    let l: Box<dyn Loud> = Box::new(Dog { n: 5 }); println!("{} {}", l.shout(), l.legs()); let up: Box<dyn Animal> = l; println!("{}", up.name()); let w: &dyn Loud = &Wrap(3); println!("{}", w.shout());
    let mut v = V2 { x: 1.0, y: 2.0 } + V2 { x: 0.5, y: 0.5 } * 2.0; v += -V2 { x: 1.0, y: 1.0 }; println!("{v} {v:?} {:>12}|", format!("{v}"));
    let mut g = Grid { w: 2, d: vec![0; 4] }; g[(1, 1)] = 7; g[(0, 1)] += 3; println!("{:?} {}", g.d, g[(1, 1)]);
    let mut s = Stack::new(); s.push(1).push(2).push(3); println!("{:?}", s.peek()); println!("{:?} {} {:?}", s.pop(), s.len(), s.first()); let mut st = Stack::new(); st.push("a".to_string()); println!("{:?}", st.peek());
    println!("{:?}", Fib { a: 0, b: 1 }.skip(3).step_by(2).take(5).collect::<Vec<_>>()); println!("{}", Fib { a: 0, b: 1 }.take_while(|x| *x < 100).filter(|x| x % 2 == 0).sum::<u32>());
    println!("{} {} {} {}", apply(|x| x + 3, 1), apply(double, 5), boxed(7)(6), apply(&*boxed(2), 1)); let name = String::from("once"); println!("{}", once(Box::new(move || name + "!")));
    let mut total = 0; run(&mut |x| total += x * 10); println!("{total}"); let fs: [(&str, fn(i32) -> i32); 2] = [("d", double), ("n", |x| -x)]; for (n, f) in fs { println!("{n} {}", f(4)) }
    let mut fv: Vec<Box<dyn FnMut() -> i32>> = vec![]; for k in 1..4 { let mut c = k; fv.push(Box::new(move || { c += k; c })) } for f in &mut fv { f(); } println!("{:?}", fv.iter_mut().map(|f| f()).collect::<Vec<_>>());
    println!("{} {} {}", largest(&[3, 9, 2]), largest(&[1.5, 0.2]), largest(&['x', 'b']));
    let mut m: HashMap<&str, Vec<i32>> = HashMap::new(); for (k, v) in [("a", 1), ("b", 2), ("a", 3)] { m.entry(k).or_default().push(v) } let mut ks: Vec<_> = m.iter().collect(); ks.sort(); println!("{ks:?} {:?} {}", m.get("z"), m.contains_key("b")); m.remove("a"); println!("{}", m.len());
    let mut mm: HashMap<u64, String> = (0..50).map(|i| (i * 7919, format!("v{i}"))).collect(); mm.retain(|k, _| k % 2 == 0); let mut t: Vec<_> = mm.into_iter().collect(); t.sort(); println!("{} {:?}", t.len(), &t[..2]);
}
