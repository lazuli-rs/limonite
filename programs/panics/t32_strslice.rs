// T32 (docs/TORTURE.md): slicing a str inside a multi-byte char, after slices at good boundaries
fn cut(s: &str, a: usize, b: usize) -> &str { &s[a..b] }

fn main() {
    let s = String::from("ab€dé日x");
    println!("{:?} {:?} {:?}", cut(&s, 0, 2), cut(&s, 2, 5), cut(&s, 6, 8));
    println!("get {:?} {:?}", s.get(3..5), s.get(2..5));
    let end = std::hint::black_box(9);
    println!("cutting 8..{}", end);
    println!("{}", cut(&s, 8, end));
}
