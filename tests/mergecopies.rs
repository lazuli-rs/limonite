// A value set on several ways, then copied into a named variable (`let id = ..` after a match): the JS keeps one
// variable when nothing sets the first again (js.rs `merge_copies`); when something does, the copy stays.
use std::hint::black_box;

fn slot(free: &mut Vec<u32>, table: &mut Vec<u32>, v: u32) -> (u32, u32) {
    let (id, generation) = match free.pop() {
        None => { table.push(v); (table.len() as u32 - 1, 0) }
        Some(i) => { table[i as usize] += 1; (i, table[i as usize]) }
    };
    let f = move || id * 100 + generation;
    println!("slot {id} generation {generation} -> {}", f());
    (id, generation)
}

fn saved(n: u32) -> (u32, u32) {
    // copied, then the first set again: the copy keeps the old value
    let mut cur = if n > 2 { n * 3 } else { n + 1 };
    let saved = cur;
    cur += 5;
    if n % 2 == 0 { cur *= 2 }
    (saved, cur)
}

fn snapshots(n: u32) -> Vec<Box<dyn Fn() -> u32>> {
    // in a loop, the first set again on the next round: each closure keeps its round's value
    let mut fs: Vec<Box<dyn Fn() -> u32>> = vec![];
    let mut k = 1;
    for i in 0..n {
        k = if i % 2 == 0 { k + i } else { k * 2 };
        let snap = k;
        fs.push(Box::new(move || snap));
    }
    fs
}

fn last_of(xs: &[i64]) -> i64 {
    let mut acc = 0i64;
    let mut last = -1i64;
    for &x in xs {
        let y = if x < 0 { -x } else if x > 1000 { x / 7 } else { x * 3 };
        let z = y;
        acc += z;
        last = z;
    }
    acc * 1000 + last
}

fn big(c: bool, a: u64, b: u64) -> u64 {
    let v = if c { a.wrapping_mul(0x1_0000_0001) } else { b ^ 0xffff_ffff_0000 };
    let w = v;
    w.rotate_left(13) ^ (w >> 3)
}

fn main() {
    let (mut free, mut table) = (black_box(vec![]), black_box(vec![]));
    for v in [5, 6, 7] { slot(&mut free, &mut table, v); }
    free.push(1);
    let (id, generation) = slot(&mut free, &mut table, 9);
    println!("{id} {generation} {table:?}");
    for n in 0..5 { println!("{:?}", saved(black_box(n))); }
    println!("{:?}", snapshots(black_box(6)).iter().map(|f| f()).collect::<Vec<_>>());
    println!("{}", last_of(black_box(&[3, -4, 5000, 12, -1])));
    println!("{} {}", big(black_box(true), 0x1234_5678_9abc, 7), big(black_box(false), 1, 0xdead_beef_cafe));
}
