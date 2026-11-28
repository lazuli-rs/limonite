// Clones that rustc generates: tuples and closures cloned through generic code, and Option/Vec of them.
fn dup<T: Clone>(x: &T) -> (T, T) { (x.clone(), x.clone()) }

fn main() {
    let t = (String::from("a"), vec![1, 2], 7u8);
    let (mut a, b) = dup(&t);
    a.0.push('!'); a.1.push(3);
    println!("{t:?} {a:?} {b:?}");
    let o: Option<(String, Vec<u32>)> = Some(("x".into(), vec![9]));
    let mut p = o.clone();
    if let Some(q) = &mut p { q.0 += "y"; q.1.clear() }
    println!("{o:?} {p:?}");
    let v = vec![(1, "one".to_string()), (2, "two".to_string())];
    let last = v.iter().last().cloned();
    println!("{last:?} {:?}", v.iter().cloned().map(|(n, s)| format!("{s}{n}")).collect::<Vec<_>>());
    // a closure is Clone when its captures are; the copy has its own state
    let name = String::from("n");
    let mut count = 0;
    let mut f = move || { count += 1; format!("{name}{count}") };
    let mut g = f.clone();
    println!("{} {} {} {}", f(), f(), g(), f());
    let fs: Vec<_> = (0..3).map(|i| move |x: i32| x * i).collect();
    let fs2 = fs.clone();
    println!("{:?}", fs2.iter().map(|h| h(10)).collect::<Vec<_>>());
    let nested = ((1, (String::from("deep"), [Some(2u64), None])), 'z');
    let n2 = dup(&nested).1;
    println!("{n2:?}");
}
