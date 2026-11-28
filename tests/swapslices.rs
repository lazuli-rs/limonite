// swap_with_slice and ptr::swap_nonoverlapping on elements of several kinds (std swaps them as raw bytes)
fn main() {
    let mut a: Vec<Option<u32>> = vec![Some(1), None, Some(3), Some(4), None, Some(6)];
    let (x, y) = a.split_at_mut(3);
    x.swap_with_slice(y);
    println!("{:?}", a);
    let mut s: Vec<String> = (0..6).map(|i| format!("s{i}")).collect();
    let (x, y) = s.split_at_mut(3);
    x.swap_with_slice(y);
    println!("{:?}", s);
    let mut b = [[1u8, 2], [3, 4], [5, 6], [7, 8]];
    let (x, y) = b.split_at_mut(2);
    x.swap_with_slice(y);
    println!("{:?}", b);
    let mut n = [1u64, 2, 3, 4, 5, 6, 7, 8];
    unsafe { std::ptr::swap_nonoverlapping(n.as_mut_ptr(), n.as_mut_ptr().add(5), 3) };
    println!("{:?}", n);
    let mut v: Vec<(u16, char)> = vec![(1, 'a'), (2, 'b'), (3, 'c'), (4, 'd')];
    let (x, y) = v.split_at_mut(2);
    x.swap_with_slice(y);
    println!("{:?}", v);
}
