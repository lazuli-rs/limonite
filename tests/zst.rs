// Iterating over zero-sized elements: std keeps the remaining count in the end pointer.
fn main() {
    let a = [(), (), ()];
    println!("{}", a.iter().count());
    println!("{}", a.iter().cloned().count());
    let mut n = 0; for _ in a.iter() { n += 1; if n > 10 { println!("runaway"); break } } println!("{n}");
    let v: Vec<()> = vec![(); 5];
    println!("{} {}", v.iter().count(), v.into_iter().count());
    #[derive(Clone, Copy, Debug, PartialEq)] struct Marker;
    let m = [Marker; 4];
    println!("{:?} {} {:?}", m.iter().rev().count(), m.iter().skip(1).len(), m.iter().nth(3));
    let mut it = m.iter(); it.next(); it.next_back();
    println!("{} {:?}", it.len(), it.collect::<Vec<_>>());
    let (a, b): (Vec<u8>, Vec<()>) = [(1, ()), (2, ())].iter().cloned().unzip();
    println!("{a:?} {}", b.len());
    let e: Vec<()> = Vec::new();
    println!("{}", e.iter().count());
}
