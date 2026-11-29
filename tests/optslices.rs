// Option::as_slice and as_mut_slice, and FilterMap::next_chunk (found by the torture tests, T11: std makes them from
// the payload's byte offset in the Option, offset_of!(Option<T>, Some.0); patch-std.py), and a slice::from_mut of an
// object written whole through the slice
#![feature(iter_next_chunk)]
use std::hint::black_box;
#[derive(Debug, Clone, Copy)] struct P { x: u8, y: u32 }
fn main() {
    chunks();
    println!("{:?} {:?}", black_box(Some(7u8)).as_slice(), black_box(None::<u8>).as_slice());
    println!("{:?}", black_box(Some(70000u32)).as_slice());
    println!("{:?}", black_box(Some(P { x: 1, y: 2 })).as_slice());
    println!("{:?}", black_box(Some("hi")).as_slice());
    let mut o = Some(P { x: 3, y: 4 }); o.as_mut_slice()[0].y = 9; println!("{:?}", o);
    let mut q = Some(P { x: 5, y: 6 }); q.as_mut_slice()[0] = P { x: 7, y: 8 }; println!("{:?}", q);
    let mut n = Some(3u16); n.as_mut_slice()[0] += 4; println!("{:?} {:?}", n, None::<u16>.as_mut_slice());
    let mut v = P { x: 1, y: 1 }; std::slice::from_mut(&mut v)[0] = P { x: 2, y: 2 }; println!("{:?}", v);
    let mut b = Some(Box::new(5)); *b.as_mut_slice()[0] += 1; println!("{:?}", b);
}

fn chunks() {
    println!("{:?}", (0..5).filter_map(|x: i32| Some(x * 2)).next_chunk::<2>());
    println!("{:?}", (0..5).filter_map(|x: i32| (x > 3).then_some(x)).next_chunk::<2>().map_err(|e| e.as_slice().to_vec()));
    println!("{:?}", "ab".chars().filter_map(|c| Some(c as u32)).next_chunk::<2>());
}
