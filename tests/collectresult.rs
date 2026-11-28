// collect::<Result<_, _>>() and Option stop at the first Err/None and return it.
struct Flat<I> { inner: I, cur: Option<std::ops::Range<i32>> }
impl<I: Iterator<Item = Result<std::ops::Range<i32>, bool>>> Iterator for Flat<I> {
    type Item = Result<i32, bool>;
    fn next(&mut self) -> Option<Self::Item> {
        loop {
            if let Some(r) = &mut self.cur { if let Some(x) = r.next() { return Some(Ok(x)) } self.cur = None }
            match self.inner.next()? { Ok(r) => self.cur = Some(r), Err(e) => return Some(Err(e)) }
        }
    }
}
fn data() -> std::vec::IntoIter<Result<std::ops::Range<i32>, bool>> { vec![Ok(0..2), Err(false), Ok(2..4), Err(true), Ok(4..6)].into_iter() }
fn main() {
    let a: Result<Vec<i32>, bool> = vec![Ok(1), Err(false), Ok(2), Err(true)].into_iter().collect();
    println!("{a:?}");
    let b: Result<Vec<i32>, bool> = Flat { inner: data(), cur: None }.collect();
    println!("{b:?}");
    let mut n = 0;
    let c: Option<Vec<i32>> = (0..10).map(|i| { n += 1; if i == 3 { None } else { Some(i) } }).collect();
    println!("{c:?} {n}");
    let s: Result<i32, String> = ["1", "2", "x", "y"].iter().map(|s| s.parse::<i32>().map_err(|_| format!("bad {s}"))).sum();
    println!("{s:?}");
}
