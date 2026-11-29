// Addresses of references to plain values that crossed function boundaries (docs/REFERENCES.md): from a parameter,
// from a call's result, two calls down, in generic and recursive functions, and `ptr::eq` of two references that came
// different ways to one place. Prints only offsets and comparisons: addresses differ between runs and targets.
use std::ptr;

fn offset_in(base: &[u32], r: &u32) -> isize { (r as *const u32 as isize - base.as_ptr() as isize) / 4 }
fn pick(v: &[u32], i: usize) -> &u32 { &v[i] }
fn pick_twice(v: &[u32], i: usize) -> &u32 { pick(v, i) }
fn through(v: &[u32], r: &u32) -> isize { offset_in(v, r) }
fn generic_addr<T>(r: &T) -> *const T { r as *const T }
fn deepest(v: &[u32], r: &u32, depth: u32) -> isize { if depth == 0 { offset_in(v, r) } else { deepest(v, r, depth - 1) } }
fn largest(v: &[u32]) -> &u32 { v.iter().max().unwrap() }

fn main() {
    let v = vec![5u32, 9, 2, 9, 1];
    println!("{} {} {}", offset_in(&v, &v[3]), offset_in(&v, pick(&v, 2)), offset_in(&v, pick_twice(&v, 4)));
    println!("{} {}", through(&v, pick(&v, 1)), deepest(&v, pick_twice(&v, 3), 5));
    println!("{} {}", offset_in(&v, largest(&v)), *largest(&v));
    // the same place by two ways, and two places holding equal values
    println!("{} {} {}", ptr::eq(pick(&v, 1), &v[1]), ptr::eq(pick(&v, 1), &v[3]), ptr::eq(generic_addr(&v[2]), pick_twice(&v, 2)));
    // generic over a plain value, and over an object (which already has an address)
    let bytes = [1u8, 2, 3];
    let pairs = [(1u32, 2u32), (3, 4)];
    println!("{} {}", generic_addr(&bytes[2]) as usize - bytes.as_ptr() as usize, (generic_addr(&pairs[1]) as usize - pairs.as_ptr() as usize) / 8);
}
