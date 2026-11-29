// T20 (docs/TORTURE.md): closures capturing &mut u64, a moved Vec, a Cell and an Rc, stored in a struct, called through Box<dyn FnMut>, then panicking
use std::cell::Cell;
use std::rc::Rc;

struct Machine<'a> {
    name: &'static str,
    step: Box<dyn FnMut(u32) -> u64 + 'a>,
    after: Vec<Box<dyn FnMut(u64) -> u64 + 'a>>,
    calls: u32,
}

impl<'a> Machine<'a> {
    fn run(&mut self, x: u32) -> u64 {
        self.calls += 1;
        let mut v = (self.step)(x);
        for f in self.after.iter_mut() { v = f(v); }
        v
    }
}

fn make_step<'a>(total: &'a mut u64, mut hist: Vec<u64>, ticks: &'a Cell<u32>, shared: Rc<Cell<u64>>) -> Box<dyn FnMut(u32) -> u64 + 'a> {
    Box::new(move |x: u32| {
        ticks.set(ticks.get() + 1);
        let add = (x as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ (*total >> 7);
        *total = total.wrapping_add(add).rotate_left(x % 64);
        hist.push(*total);
        shared.set(shared.get() ^ *total);
        let last = hist.len() - 1;
        // the moved Vec lives in the closure: its earlier contents must still be there
        let back = hist[last / 2];
        println!("  step x={x} total={:#018x} hist.len={} hist[{}]={back:#x} ticks={}", *total, hist.len(), last / 2, ticks.get());
        if x == 13 {
            let sum: u64 = hist.iter().fold(0u64, |a, b| a.wrapping_add(*b));
            panic!("step {x} gave up: total {:#x}, {} entries, sum {sum:#x}, first {:#x}", *total, hist.len(), hist[0]);
        }
        *total ^ back
    })
}

fn main() {
    let mut total: u64 = 0xffff_ffff_0000_0001;
    let ticks = Cell::new(0u32);
    let shared = Rc::new(Cell::new(0u64));
    let hist = vec![u64::MAX, 1 << 63, 0x1_0000_0000];
    let mut seen: Vec<u64> = Vec::new();
    {
        let mut scale = 1u64;
        let shared2 = Rc::clone(&shared);
        let mut m = Machine {
            name: "m1",
            step: make_step(&mut total, hist, &ticks, Rc::clone(&shared)),
            after: vec![
                Box::new(move |v: u64| { scale = scale.wrapping_mul(3).wrapping_add(v & 0xff); v.wrapping_add(scale) }),
                Box::new(|v: u64| { seen.push(v); v ^ shared2.get() }),
            ],
            calls: 0,
        };
        for x in [1u32, 31, 32, 63, 64, 2] {
            let r = m.run(x);
            println!("{} call {} -> {r:#018x} shared {:#x}", m.name, m.calls, shared.get());
        }
        // swap the stored closure for a fresh one through the same Box<dyn FnMut> slot
        let mut local = 5u64;
        let mut inner: Box<dyn FnMut(u32) -> u64> = Box::new(move |x| { local = local.wrapping_mul(x as u64 + 1); local });
        println!("inner {} {} {}", inner(1), inner(2), inner(u32::MAX));
        let old = std::mem::replace(&mut m.after, Vec::new());
        println!("replaced {} after-closures, ticks {}", old.len(), ticks.get());
        drop(old);
        m.after.push(Box::new(move |v| v.wrapping_add(inner(3))));
        let r = m.run(7);
        println!("{} call -> {r:#x}", m.name);
        drop(m);
    }
    println!("total after first machine {total:#x}, seen {:x?}, ticks {}", seen, ticks.get());
    let mut m2 = Machine { name: "m2", step: make_step(&mut total, vec![0; 2], &ticks, shared), after: Vec::new(), calls: 0 };
    for x in [3u32, 8, 13, 21] {
        let r = m2.run(x);
        println!("{} call {} -> {r:#x}", m2.name, m2.calls);
    }
    println!("unreachable");
}
