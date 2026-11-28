// iterating vectors and arrays of zero-sized values
fn main() {
    let v = vec![(); 4];
    let mut n = 0;
    for () in v { n += 1 }
    let mut it = vec![(), ()].into_iter();
    println!("{} {:?} {:?} {:?} {:?}", n, it.next(), it.size_hint(), it.next(), it.next());
    let a = [(); 3];
    println!("{}", a.into_iter().count());
    let w: Vec<Vec<()>> = vec![vec![(); 2], vec![]];
    println!("{:?}", w.into_iter().map(|x| x.into_iter().count()).collect::<Vec<_>>());
}
