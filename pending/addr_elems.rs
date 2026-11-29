// Element addresses against the array's start (docs/ADDRESSES.md): natively index * size_of::<T>() for every element
// kind, through `as_ptr().add(i)`, `&v[i]` and iterators; and pointers to elements ordered as the elements are.
use std::mem::size_of;
fn gap<T>(v: &[T], i: usize) -> usize { (v.as_ptr().wrapping_add(i) as usize - v.as_ptr() as usize) / size_of::<T>() }
fn gap_ref<T>(v: &[T], i: usize) -> usize { (&v[i] as *const T as usize - v.as_ptr() as usize) / size_of::<T>() }
fn gaps<T>(v: &[T]) -> Vec<usize> { v.iter().map(|x| (x as *const T as usize - v.as_ptr() as usize) / size_of::<T>()).collect() }
fn ordered<T>(v: &[T]) -> bool { v.windows(2).all(|w| (&w[0] as *const T) < (&w[1] as *const T)) && (&v[v.len() - 1] as *const T) > (&v[0] as *const T) }
fn show<T>(name: &str, v: &[T]) { println!("{name}: {} {} {:?} {}", gap(v, 2), gap_ref(v, 2), gaps(v), ordered(v)) }

struct S { a: u32, b: String }
#[allow(dead_code)]
enum E { A(u32), B(String), C }
fn main() {
    show("u8", &[1u8, 2, 3]);
    show("u32", &[1u32, 2, 3]);
    show("u64", &[1u64, 2, 3]);
    show("u128", &[1u128, 2, 3]);
    show("f64", &[1.0f64, 2.0, 3.0]);
    show("bool", &[true, false, true]);
    show("char", &['a', 'b', 'c']);
    show("Option<u32>", &[Some(1u32), None, Some(3)]);
    show("Option<u8>", &[Some(1u8), None, Some(3)]);
    show("(u32, u32)", &[(1u32, 2u32), (3, 4), (5, 6)]);
    show("(u8, u64)", &[(1u8, 2u64), (3, 4), (5, 6)]);
    show("[u8; 3]", &[[1u8, 2, 3], [4, 5, 6], [7, 8, 9]]);
    let ss = vec![S { a: 1, b: "x".into() }, S { a: 2, b: "y".into() }, S { a: 3, b: "z".into() }];
    show("S", &ss);
    show("String", &[String::from("a"), String::from("b"), String::from("c")]);
    show("Box<u32>", &[Box::new(1u32), Box::new(2), Box::new(3)]);
    show("Vec<u8>", &[vec![1u8], vec![2], vec![3]]);
    show("E", &[E::A(1), E::B("b".into()), E::C]);
    show("Option<S>", &[Some(S { a: 4, b: "w".into() }), None, None]);
    show("&str", &["a", "bb", "ccc"]);
    // the vector itself, not through a generic function
    let v = vec![(1u32, 2u32), (3, 4), (5, 6)];
    println!("vec: {} {}", (&v[2] as *const (u32, u32) as usize - v.as_ptr() as usize) / 8, unsafe { (&v[2] as *const (u32, u32)).offset_from(v.as_ptr()) });
    let mut grown: Vec<(u32, u32)> = Vec::new();
    for i in 0..40 { grown.push((i, i)) }
    println!("grown: {} {}", (&grown[39] as *const (u32, u32) as usize - grown.as_ptr() as usize) / 8, gaps(&grown).iter().sum::<usize>());
    println!("{} {}", ss.iter().map(|s| s.a as usize + s.b.len()).sum::<usize>(), v.len());
}
