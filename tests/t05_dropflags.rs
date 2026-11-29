// T05 (docs/TORTURE.md): moves out of a field (struct, tuple, Box, array pattern, enum binding, closure capture) in one branch only, then reassignment of the field or the whole value, with the moved value observed and every drop logged in order
use std::cell::RefCell;
use std::hint::black_box;

thread_local! {
    static LOG: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}
fn log(s: String) {
    LOG.with(|l| l.borrow_mut().push(s));
}
fn flush(label: &str) {
    let v = LOG.with(|l| std::mem::take(&mut *l.borrow_mut()));
    println!("{label}: {}", v.join(", "));
}

#[derive(Debug)]
struct N {
    name: String,
    val: u64,
}
impl N {
    fn new(name: &str, val: u64) -> N {
        N { name: name.to_string(), val }
    }
}
impl Drop for N {
    fn drop(&mut self) {
        log(format!("drop {}={}", self.name, self.val));
    }
}

struct Pair {
    a: N,
    b: N,
    n: u32,
}

struct Outer {
    p: Pair,
    c: N,
}

#[inline(never)]
fn consume(n: N) -> u64 {
    log(format!("consume {}", n.name));
    n.val
}

fn struct_field(cond: bool) {
    let mut s = Pair { a: N::new("a", 1), b: N::new("b", 2), n: 0 };
    if cond {
        let mut taken = s.a;
        log(format!("took {}", taken.name));
        // reassign the moved-out field, then change both; neither may see the other
        s.a = N::new("a2", 10);
        taken.val += 100;
        s.a.val += 1;
        log(format!("taken {} {} / s.a {} {}", taken.name, taken.val, s.a.name, s.a.val));
    } else {
        s.n += 1;
        log("kept".into());
    }
    s.b.val *= 3;
    log(format!("end of scope n={}", s.n));
}

fn reassign_maybe_moved(cond: bool) {
    let mut s = Pair { a: N::new("a", 1), b: N::new("b", 2), n: 0 };
    if cond {
        let v = consume(s.a);
        log(format!("got {v}"));
    }
    // s.a may or may not be initialized here: the assignment drops the old value only if it is
    s.a = N::new("fresh", 3);
    log(format!("s.a = {} {}", s.a.name, s.a.val));
}

fn whole_reassign(cond: bool) {
    let mut s = Pair { a: N::new("a", 1), b: N::new("b", 2), n: 7 };
    let mut kept = None;
    if cond {
        kept = Some(s.b);
    }
    // assigning the whole struct drops what is left of the old one: a, and b only if it was not moved
    s = Pair { a: N::new("a'", 11), b: N::new("b'", 12), n: 8 };
    log(format!("new s {} {} {}", s.a.name, s.b.name, s.n));
    if let Some(k) = kept.as_mut() {
        k.val = 222;
    }
    log(format!("kept {:?}", kept.as_ref().map(|k| (&k.name, k.val))));
}

fn nested(cond: u32) {
    let mut o = Outer { p: Pair { a: N::new("pa", 1), b: N::new("pb", 2), n: 0 }, c: N::new("c", 3) };
    match cond {
        0 => {
            let x = o.p.a;
            log(format!("moved {}", x.name));
        }
        1 => {
            let p = o.p;
            log(format!("moved whole p ({}, {})", p.a.name, p.b.name));
            o.p = Pair { a: N::new("pa2", 4), b: N::new("pb2", 5), n: 1 };
        }
        2 => {
            drop(o.c);
            o.c = N::new("c2", 6);
            let y = o.p.b;
            drop(y);
        }
        _ => log("nothing moved".into()),
    }
    log(format!("end nested {cond}"));
}

fn tuple_and_box(cond: bool) {
    let t = (N::new("t0", 0), N::new("t1", 1), N::new("t2", 2));
    let b = Box::new(Pair { a: N::new("ba", 10), b: N::new("bb", 20), n: 5 });
    if cond {
        let x = t.1;
        let y = b.a; // a partial move out of a Box
        log(format!("moved {} and {}, box n={}", x.name, y.name, b.n));
    } else {
        log(format!("not moved, {} {}", t.0.name, b.b.name));
    }
    log("end tuple_and_box".into());
}

fn array_pattern(cond: bool) {
    let arr = [N::new("e0", 0), N::new("e1", 1), N::new("e2", 2), N::new("e3", 3)];
    if cond {
        let [_, second, .., last] = arr;
        log(format!("took {} {}", second.name, last.name));
    } else {
        log(format!("len {}", arr.len()));
    }
    log("end array_pattern".into());
}

fn enum_binding(sel: u32) {
    let o: Option<N> = if sel == 3 { None } else { Some(N::new("opt", sel as u64)) };
    let r: Result<N, N> = if sel % 2 == 0 { Ok(N::new("ok", 0)) } else { Err(N::new("err", 1)) };
    match o {
        Some(n) if sel == 0 => {
            log(format!("bound {}", n.name));
        }
        Some(ref n) => log(format!("borrowed {}", n.name)),
        None => log("none".into()),
    }
    if let Err(e) = r {
        log(format!("err moved {}", e.name));
    }
    log(format!("end enum_binding {sel}"));
}

fn closure_capture(cond: bool) {
    let mut s = Pair { a: N::new("ca", 1), b: N::new("cb", 2), n: 0 };
    if cond {
        let f = move || {
            let v = s.a.val;
            log(format!("closure owns {}", s.a.name));
            v
        };
        log(format!("closure built, n still {}", s.n));
        let v = f();
        log(format!("closure returned {v}"));
        s.a = N::new("ca2", 9);
    }
    s.n = 1;
    log(format!("end closure_capture {} {}", s.a.name, s.n));
}

fn loop_moves() {
    let mut slot = N::new("slot0", 0);
    let mut spare: Option<N> = None;
    for i in 1..=5u64 {
        if black_box(i % 2 == 0) {
            let old = slot;
            log(format!("iter {i}: moved {}", old.name));
            slot = N::new(&format!("slot{i}"), i);
            if i == 4 {
                spare = Some(old);
            }
        } else {
            slot.val += 10;
            log(format!("iter {i}: bumped {}", slot.val));
        }
    }
    log(format!("spare {:?}", spare.as_ref().map(|s| &s.name)));
}

fn conditional_init(cond: bool) {
    let x: N;
    let y: N;
    if cond {
        x = N::new("x", 1);
        log("x set".into());
    } else {
        y = N::new("y", 2);
        log(format!("y set {}", y.val));
    }
    log("end conditional_init".into());
}

fn main() {
    for c in [true, false] {
        struct_field(black_box(c));
        flush(&format!("struct_field({c})"));
        reassign_maybe_moved(black_box(c));
        flush(&format!("reassign_maybe_moved({c})"));
        whole_reassign(black_box(c));
        flush(&format!("whole_reassign({c})"));
        tuple_and_box(black_box(c));
        flush(&format!("tuple_and_box({c})"));
        array_pattern(black_box(c));
        flush(&format!("array_pattern({c})"));
        closure_capture(black_box(c));
        flush(&format!("closure_capture({c})"));
        conditional_init(black_box(c));
        flush(&format!("conditional_init({c})"));
    }
    for k in 0..4 {
        nested(black_box(k));
        flush(&format!("nested({k})"));
        enum_binding(black_box(k));
        flush(&format!("enum_binding({k})"));
    }
    loop_moves();
    flush("loop_moves");
}
