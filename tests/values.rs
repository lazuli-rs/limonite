use std::mem;
#[derive(Clone, Copy, Debug, PartialEq)]
struct P { x: i32, y: i32 }
#[derive(Clone, Debug, PartialEq, Default)]
struct Big { name: String, at: Option<Pt>, list: Vec<i32> }
#[derive(Clone, Copy, Debug, PartialEq, Default)]
struct Pt { a: u8, b: (i16, bool) }
#[derive(Clone, Debug, PartialEq)]
enum Shape { Dot, Circle(f64), Rect { w: f64, h: f64 }, Group(Vec<Shape>) }
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Level { Low = 1, Mid = 5, High = 10 }
fn bump(p: &mut P) { p.x += 1; }
fn take_p(mut p: P) -> P { p.x = 100; p }
fn grow(s: &mut Shape) { match s { Shape::Circle(r) => *r *= 2.0, Shape::Rect { w, h } => { *w += 1.0; mem::swap(w, h) } Shape::Group(v) => for x in v { grow(x) }, Shape::Dot => *s = Shape::Circle(1.0) } }
fn main() {
    let mut a = P { x: 1, y: 2 };
    let b = a; a.x = 9; println!("{a:?} {b:?}");
    let c = take_p(a); println!("{a:?} {c:?}");
    bump(&mut a); println!("{a:?}");
    let mut arr = [a, b, c]; let arr2 = arr; arr[0].y = -1; println!("{arr:?} {arr2:?}");
    { let r = &mut arr[1]; r.x = 50; *r = P { x: r.x + 1, y: 0 }; r.y = 7; } println!("{arr:?}");
    arr.swap(0, 2); println!("{arr:?}");
    let (l, r) = arr.split_at_mut(1); mem::swap(&mut l[0], &mut r[1]); println!("{arr:?}");
    let old = mem::replace(&mut arr[0], P { x: 0, y: 0 }); println!("{old:?} {arr:?}");
    let mut v: Vec<P> = arr.to_vec(); v.push(old); let last = v.pop().unwrap(); v[0] = last; v[0].x = 77; println!("{v:?} {last:?}");
    for p in v.iter_mut() { p.y += 1 } println!("{v:?}");
    for p in &mut v { *p = P { x: p.y, y: p.x } } println!("{v:?}");
    let mut big = Big { name: "n".into(), at: Some(Pt { a: 1, b: (2, true) }), list: vec![1, 2] };
    let copy = big.clone(); if let Some(p) = &mut big.at { p.b.0 = 99; } big.list.push(3); big.name.push_str("ew"); println!("{big:?} {copy:?}");
    let pt = big.at; if let Some(p) = big.at.as_mut() { p.a = 200 } println!("{pt:?} {:?}", big.at);
    let taken = mem::take(&mut big); println!("{big:?} {}", taken.name);
    let t = big.at.take(); println!("{t:?} {:?}", big.at.get_or_insert(Pt::default()));
    let mut s = Shape::Group(vec![Shape::Dot, Shape::Circle(1.5), Shape::Rect { w: 1.0, h: 2.0 }]);
    let s0 = s.clone(); grow(&mut s); println!("{s:?}\n{s0:?} {}", s == s0); grow(&mut s); println!("{s:?}");
    let mut o: Option<Option<i32>> = Some(None); println!("{o:?} {}", o.is_some()); if let Some(i) = &mut o { *i = Some(4) } println!("{o:?}");
    let oo: Option<Option<Option<bool>>> = Some(Some(None)); println!("{:?} {:?}", oo, oo.flatten());
    let mut n = Some(5); if let Some(x) = &mut n { *x += 1 } if let Some(ref mut x) = n { *x *= 2 } println!("{n:?} {:?}", n.map(|x| x + 1));
    let u: Option<()> = Some(()); println!("{u:?} {:?}", None::<()>);
    println!("{:?} {} {:?}", Level::Mid, Level::High as i32, Level::Low.cmp(&Level::High)); println!("{:?}", [Level::High, Level::Low, Level::Mid].iter().max());
    let mut x = 5; { let y = &mut x; *y += 1; let z = &mut *y; *z *= 2; } println!("{x}");
    let mut t = (1, "two", P { x: 3, y: 4 }); t.2.x += t.0; let (q, w, e) = t; t.0 = 50; println!("{q} {w} {e:?} {t:?}");
    let mut grid = [[0i32; 3]; 2]; grid[1][2] = 5; let row = grid[1]; grid[1][0] = 8; println!("{grid:?} {row:?}");
    let mut vv = vec![vec![0; 2]; 2]; vv[0][1] = 4; let inner = vv[0].clone(); vv[0][0] = 1; println!("{vv:?} {inner:?}");
    let mut nested = vec![Some(P { x: 1, y: 1 }), None]; if let Some(p) = nested[0].as_mut() { p.x = 10 } let y = nested[0]; nested[0] = None; println!("{nested:?} {y:?}");
    let bx = Box::new(P { x: 1, y: 2 }); let mut un = *bx; un.x = 3; println!("{un:?}"); let mut b2 = Box::new(5); *b2 += 1; println!("{b2}");
    let mut s1 = String::from("a"); let s2 = mem::replace(&mut s1, "b".to_string()); println!("{s1}{s2}"); mem::swap(&mut s1, &mut String::from("zz")); println!("{s1}");
    let res: Result<u8, String> = "300".parse::<u8>().map_err(|e| e.to_string()); println!("{res:?} {:?}", "42".parse::<i32>());
    let mut v = vec![3, 1, 2]; let m = v.iter_mut().max().unwrap(); *m = 0; println!("{v:?}");
    let mut st = [P { x: 1, y: 1 }; 3]; for i in 0..3 { st[i].x = i as i32; } println!("{st:?}");
    let mut p = P { x: 0, y: 0 }; let mut all = vec![]; for i in 0..3 { p.x = i; all.push(p); } println!("{all:?}");
}
