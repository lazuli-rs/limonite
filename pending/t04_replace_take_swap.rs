// T04 (docs/TORTURE.md): mem::replace, mem::take and mem::swap over `&mut` to a local, a field, an array element, box contents and an enum payload, for direct values (i32, u64, Option<i32>, nullable Option<Box<_>>) and aggregates (struct, String, Vec, [u8; 3], payload enum), inline and through a generic function; the returned value must not change when the place is written afterwards
use std::fmt::Debug;
use std::mem;

#[derive(Debug, Clone, Default, PartialEq)]
struct Pt {
    x: i32,
    y: i32,
}

#[derive(Debug, Clone, Default, PartialEq)]
enum Shape {
    #[default]
    Empty,
    Circle(Pt, u32),
    Line { from: Pt, to: Pt },
    Label(String),
}

#[derive(Debug, Default)]
struct Holder {
    n: i32,
    w: u64,
    o: Option<i32>,
    ob: Option<Box<Pt>>,
    pt: Pt,
    s: String,
    v: Vec<u16>,
    a: [u8; 3],
    sh: Shape,
}

#[derive(Debug)]
enum Slot {
    Num(i32),
    Wide(u64),
    Pair(Pt, String),
    Many { v: Vec<u16>, a: [u8; 3], o: Option<Box<Pt>> },
    Nested(Shape),
}

// generic: the place is opaque, so the backend cannot see what it points at
#[inline(never)]
fn cycle<T: Debug + Clone + Default>(label: &str, place: &mut T, a: T, b: T, mutate: impl Fn(&mut T)) {
    let old = mem::replace(place, a);
    mutate(place);
    println!("  {label}: replace -> old {:?}, place {:?}", old, place);
    let taken = mem::take(place);
    mutate(place);
    println!("  {label}: take -> {:?}, place {:?}", taken, place);
    let mut other = b;
    mem::swap(place, &mut other);
    mutate(&mut other);
    println!("  {label}: swap -> place {:?}, other {:?}", place, other);
    mutate(place);
    println!("  {label}: old {:?} taken {:?} (unchanged after writes)", old, taken);
    // put the old value back by swapping with the value we got out
    let mut back = old.clone();
    mem::swap(place, &mut back);
    println!("  {label}: restored {:?}, displaced {:?}", place, back);
}

fn bump_pt(p: &mut Pt) {
    p.x += 1;
    p.y -= 1;
}

fn locals() {
    println!("-- locals");
    let mut n = 5i32;
    let o = mem::replace(&mut n, 6);
    n += 1;
    println!("i32 {o} {n}");
    let mut w = u64::MAX - 1;
    let o = mem::replace(&mut w, 1 << 63);
    w += 1;
    let t = mem::take(&mut w);
    println!("u64 {o} {t} {w}");
    let mut p = Pt { x: 1, y: 2 };
    let old = mem::replace(&mut p, Pt { x: 10, y: 20 });
    p.x = 99;
    println!("Pt old {old:?} now {p:?}");
    let mut q = Pt { x: -5, y: -6 };
    mem::swap(&mut p, &mut q);
    p.y = 0;
    q.y = 1;
    println!("Pt after swap p {p:?} q {q:?}");
    let mut s = String::from("first");
    let s0 = mem::take(&mut s);
    s.push_str("second");
    println!("String {s0:?} {s:?}");
    let mut ob = Some(Box::new(Pt { x: 7, y: 8 }));
    let prev = mem::replace(&mut ob, None);
    println!("Option<Box> {:?} {:?}", prev, ob);
    ob = prev;
    if let Some(b) = ob.as_mut() {
        bump_pt(b);
    }
    let mut nb: Option<Box<Pt>> = None;
    mem::swap(&mut ob, &mut nb);
    println!("swapped {:?} {:?}", ob, nb);
    let mut sh = Shape::Line { from: Pt { x: 0, y: 0 }, to: Pt { x: 3, y: 4 } };
    let old = mem::replace(&mut sh, Shape::Circle(Pt { x: 1, y: 1 }, 9));
    if let Shape::Circle(c, r) = &mut sh {
        c.x = 100;
        *r += 1;
    }
    println!("Shape old {old:?} now {sh:?}");
    let mut a = [1u8, 2, 3];
    let old = mem::replace(&mut a, [7, 8, 9]);
    a[1] = 0;
    println!("array old {old:?} now {a:?}");
    cycle("local i32", &mut n, 1, 2, |x| *x *= 10);
    cycle("local Pt", &mut p, Pt { x: 1, y: 1 }, Pt { x: 2, y: 2 }, bump_pt);
    cycle("local Shape", &mut sh, Shape::Label("lbl".into()), Shape::Circle(Pt { x: 5, y: 5 }, 5), |s| {
        if let Shape::Label(l) = s {
            l.push('+')
        }
    });
}

fn fields() {
    println!("-- fields");
    let mut h = Holder { n: 1, w: 2, o: Some(3), ob: Some(Box::new(Pt { x: 4, y: 4 })), pt: Pt { x: 5, y: 5 }, s: "six".into(), v: vec![7, 7], a: [8, 8, 8], sh: Shape::Circle(Pt { x: 9, y: 9 }, 9) };
    let n = mem::replace(&mut h.n, -1);
    let w = mem::replace(&mut h.w, u64::MAX);
    let o = mem::take(&mut h.o);
    let ob = mem::take(&mut h.ob);
    let pt = mem::replace(&mut h.pt, Pt { x: 50, y: 50 });
    let s = mem::take(&mut h.s);
    let v = mem::replace(&mut h.v, vec![70]);
    let a = mem::replace(&mut h.a, [80, 81, 82]);
    let sh = mem::take(&mut h.sh);
    h.n -= 1;
    h.w ^= 0xff;
    h.o = Some(30);
    h.pt.x += 1;
    h.s.push_str("SIX");
    h.v.push(71);
    h.a[0] = 0;
    h.sh = Shape::Label("new".into());
    println!("got {n} {w} {o:?} {ob:?} {pt:?} {s:?} {v:?} {a:?} {sh:?}");
    println!("now {h:?}");
    // swap fields of two holders, and a field with a local
    let mut g = Holder::default();
    mem::swap(&mut h.pt, &mut g.pt);
    mem::swap(&mut h.v, &mut g.v);
    mem::swap(&mut h.sh, &mut g.sh);
    mem::swap(&mut h.w, &mut g.w);
    h.pt.y = 1234;
    g.v.push(72);
    println!("h {h:?}");
    println!("g {g:?}");
    // swap two fields of the same struct
    let Holder { pt, sh, .. } = &mut g;
    let mut tmp = Shape::Circle(pt.clone(), 0);
    mem::swap(sh, &mut tmp);
    *pt = Pt { x: -1, y: -1 };
    println!("tmp {tmp:?} g.sh {:?} g.pt {:?}", g.sh, g.pt);
    cycle("field u64", &mut h.w, 11, 22, |x| *x = x.wrapping_mul(0x1_0000_0001));
    cycle("field Option<i32>", &mut h.o, Some(1), None, |x| *x = x.map(|v| v + 1));
    cycle("field Vec", &mut h.v, vec![1, 2], vec![3], |x| x.push(0));
    cycle("field [u8; 3]", &mut h.a, [1, 2, 3], [4, 5, 6], |x| x[2] += 1);
    cycle("field String", &mut h.s, "abc".into(), "xyz".into(), |x| x.push('.'));
}

fn elements() {
    println!("-- array elements");
    let mut ns = [1i32, 2, 3, 4];
    let o = mem::replace(&mut ns[2], 30);
    ns.swap(0, 2);
    println!("i32 {o} {ns:?}");
    let mut ws = [1u64 << 40, 2, 3];
    let t = mem::take(&mut ws[0]);
    let (l, r) = ws.split_at_mut(1);
    mem::swap(&mut l[0], &mut r[1]);
    println!("u64 {t} {ws:?}");
    let mut ps = [Pt { x: 1, y: 1 }, Pt { x: 2, y: 2 }, Pt { x: 3, y: 3 }];
    let old = mem::replace(&mut ps[1], Pt { x: 20, y: 20 });
    ps[1].x = 21;
    let tk = mem::take(&mut ps[0]);
    ps[0].y = 5;
    println!("Pt old {old:?} took {tk:?} now {ps:?}");
    let [a, _, c] = &mut ps;
    mem::swap(a, c);
    a.x = 300;
    println!("after swap {ps:?}");
    let mut strs = [String::from("a"), String::from("b"), String::from("c")];
    let b = mem::take(&mut strs[1]);
    strs[1].push('B');
    let (l, r) = strs.split_at_mut(2);
    mem::swap(&mut l[0], &mut r[0]);
    println!("String {b:?} {strs:?}");
    let mut obs: [Option<Box<Pt>>; 3] = [None, Some(Box::new(Pt { x: 1, y: 2 })), None];
    let o = mem::take(&mut obs[1]);
    obs[2] = o;
    obs[2].as_mut().unwrap().x = 10;
    let o2 = mem::replace(&mut obs[0], Some(Box::new(Pt { x: -1, y: -2 })));
    println!("Option<Box> {o2:?} {obs:?}");
    let mut shapes = vec![Shape::Empty, Shape::Label("x".into()), Shape::Circle(Pt { x: 1, y: 2 }, 3)];
    let old = mem::replace(&mut shapes[2], Shape::Line { from: Pt::default(), to: Pt { x: 1, y: 1 } });
    if let Shape::Line { to, .. } = &mut shapes[2] {
        to.y = 7;
    }
    shapes.swap(0, 1);
    println!("Shape old {old:?} {shapes:?}");
    let mut grid = [[1u8, 2, 3], [4, 5, 6]];
    let row = mem::replace(&mut grid[0], [9, 9, 9]);
    grid[0][1] = 0;
    let (top, bot) = grid.split_at_mut(1);
    mem::swap(&mut top[0][2], &mut bot[0][0]);
    println!("grid row {row:?} {grid:?}");
    cycle("element Pt", &mut ps[2], Pt { x: 7, y: 7 }, Pt { x: 8, y: 8 }, bump_pt);
    cycle("element i32", &mut ns[3], 40, 41, |x| *x = -*x);
    cycle("element Shape", &mut shapes[1], Shape::Circle(Pt::default(), 1), Shape::Empty, |s| {
        if let Shape::Circle(_, r) = s {
            *r *= 2
        }
    });
}

fn boxes() {
    println!("-- box contents");
    let mut bn = Box::new(5i32);
    let o = mem::replace(&mut *bn, 6);
    *bn += 1;
    println!("Box<i32> {o} {bn}");
    let mut bw = Box::new(u64::MAX);
    let t = mem::take(&mut *bw);
    *bw += 3;
    println!("Box<u64> {t} {bw}");
    let mut bp = Box::new(Pt { x: 1, y: 2 });
    let old = mem::replace(&mut *bp, Pt { x: 3, y: 4 });
    bp.x = 30;
    let mut other = Box::new(Pt { x: -1, y: -1 });
    mem::swap(&mut *bp, &mut *other);
    other.y = 40;
    println!("Box<Pt> old {old:?} bp {bp:?} other {other:?}");
    // swap the boxes themselves, then their contents
    mem::swap(&mut bp, &mut other);
    bp.x += 1000;
    println!("boxes swapped: bp {bp:?} other {other:?}");
    let mut bs = Box::new(Shape::Label("boxed".into()));
    let old = mem::replace(&mut *bs, Shape::Circle(Pt { x: 0, y: 0 }, 1));
    if let Shape::Circle(_, r) = &mut *bs {
        *r = 2;
    }
    println!("Box<Shape> old {old:?} now {bs:?}");
    let mut bv = Box::new(vec![1u16, 2]);
    let v = mem::take(&mut *bv);
    bv.push(3);
    println!("Box<Vec> {v:?} {bv:?}");
    let mut bo: Box<Option<Box<Pt>>> = Box::new(Some(Box::new(Pt { x: 1, y: 1 })));
    let inner = mem::take(&mut *bo);
    *bo = Some(Box::new(Pt { x: 2, y: 2 }));
    println!("Box<Option<Box>> {inner:?} {bo:?}");
    let mut bh = Box::new(Holder::default());
    let pt = mem::replace(&mut bh.pt, Pt { x: 9, y: 9 });
    bh.pt.x = 10;
    let a = mem::replace(&mut bh.a, [1, 2, 3]);
    bh.a[0] = 100;
    println!("Box<Holder> field {pt:?} {a:?} now {:?} {:?}", bh.pt, bh.a);
    cycle("box Pt", &mut *bp, Pt { x: 0, y: 0 }, Pt { x: 1, y: 1 }, bump_pt);
    cycle("box u64", &mut *bw, 1 << 33, 1 << 34, |x| *x += 1);
    cycle("box Option<Box>", &mut *bo, None, Some(Box::new(Pt { x: 5, y: 5 })), |o| {
        if let Some(b) = o {
            bump_pt(b)
        }
    });
}

fn payloads() {
    println!("-- enum payloads");
    let mut slots = vec![
        Slot::Num(1),
        Slot::Wide(1 << 50),
        Slot::Pair(Pt { x: 1, y: 2 }, "pair".into()),
        Slot::Many { v: vec![1, 2, 3], a: [4, 5, 6], o: Some(Box::new(Pt { x: 7, y: 8 })) },
        Slot::Nested(Shape::Circle(Pt { x: 9, y: 9 }, 9)),
    ];
    for (i, s) in slots.iter_mut().enumerate() {
        match s {
            Slot::Num(n) => {
                let o = mem::replace(n, 10);
                *n += 1;
                println!("Num got {o}, now {n}");
            }
            Slot::Wide(w) => {
                let o = mem::take(w);
                *w = o.wrapping_neg();
                println!("Wide got {o}, now {w}");
            }
            Slot::Pair(p, s) => {
                let op = mem::replace(p, Pt { x: 10, y: 20 });
                p.x += 1;
                let os = mem::take(s);
                s.push_str("fresh");
                println!("Pair got {op:?} {os:?}, now {p:?} {s:?}");
            }
            Slot::Many { v, a, o } => {
                let ov = mem::replace(v, vec![9]);
                v.push(10);
                let oa = mem::replace(a, [0; 3]);
                a[1] = i as u8;
                let oo = mem::take(o);
                *o = Some(Box::new(Pt { x: -7, y: -8 }));
                println!("Many got {ov:?} {oa:?} {oo:?}, now {v:?} {a:?} {o:?}");
            }
            Slot::Nested(sh) => {
                let o = mem::replace(sh, Shape::Label("inner".into()));
                if let Shape::Label(l) = sh {
                    l.push('!');
                }
                println!("Nested got {o:?}, now {sh:?}");
                if let Shape::Label(l) = sh {
                    let t = mem::take(l);
                    println!("  label taken {t:?} left {l:?}");
                }
            }
        }
    }
    // swap payloads of different variants
    let (l, r) = slots.split_at_mut(3);
    if let (Slot::Pair(p, _), Slot::Nested(Shape::Circle(c, _))) = (&mut l[2], &mut r[1]) {
        println!("(nested was replaced, no Circle)");
        mem::swap(p, c);
    } else if let (Slot::Pair(p, s), Slot::Many { o: Some(b), v, .. }) = (&mut l[2], &mut r[0]) {
        mem::swap(p, &mut **b);
        mem::swap(s, &mut format!("{v:?}"));
        p.y = 0;
        b.y = 1;
    }
    if let (Slot::Num(n), Slot::Wide(w)) = l.split_at_mut(1).into_mut_pair() {
        let mut as64 = *n as u64;
        mem::swap(w, &mut as64);
        *n = as64 as i32;
    }
    // replace whole slots
    let old = mem::replace(&mut slots[0], Slot::Pair(Pt::default(), "was num".into()));
    let old4 = mem::replace(&mut slots[4], Slot::Num(4));
    println!("old {old:?} {old4:?}");
    for s in &slots {
        println!("  {s:?}");
    }
    let mut sh = Shape::Line { from: Pt { x: 1, y: 1 }, to: Pt { x: 2, y: 2 } };
    if let Shape::Line { from, to } = &mut sh {
        mem::swap(from, to);
        from.x = 20;
        let o = mem::replace(to, Pt { x: -1, y: -1 });
        println!("Line field got {o:?}");
    }
    println!("{sh:?}");
    if let Shape::Line { from, .. } = &mut sh {
        cycle("payload Pt", from, Pt { x: 3, y: 3 }, Pt { x: 4, y: 4 }, bump_pt);
    }
    if let Slot::Many { v, .. } = &mut slots[3] {
        cycle("payload Vec", v, vec![5], vec![6, 6], |v| v.retain(|x| *x != 6));
    }
}

trait IntoMutPair<'a, T> {
    fn into_mut_pair(self) -> (&'a mut T, &'a mut T);
}
impl<'a, T> IntoMutPair<'a, T> for (&'a mut [T], &'a mut [T]) {
    fn into_mut_pair(self) -> (&'a mut T, &'a mut T) {
        (&mut self.0[0], &mut self.1[0])
    }
}

fn main() {
    locals();
    fields();
    elements();
    boxes();
    payloads();
}
