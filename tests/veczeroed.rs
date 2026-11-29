// vec![x; n] of an all-zero x that is an array (std's zeroed allocation): rows that are zero, not undefined (found
// while fixing the torture tests' arrays of arrays: vec![[0u8; 3]; 2] threw at the first write)
fn main() {
    let mut g = vec![[0u8; 3]; 2]; g[1][2] = 5; println!("{:?}", g);
    let f = vec![[0.0f32; 2]; 2]; println!("{:?}", f);
    let n = vec![[[0u16; 2]; 2]; 2]; println!("{:?}", n);
    let w = vec![(0u32, 0u8); 2]; println!("{:?}", w);
    let o: Vec<Option<[u8; 2]>> = vec![None; 2]; println!("{:?}", o);
    let b = vec![[false; 2]; 2]; println!("{:?}", b);
}
