// Arrays of arrays seen as one run (docs/FLATTEN.md): as_flattened(_mut), as_chunks of it, a cast to the flat array,
// pointer arithmetic past a row, a Vec<[T; N]> flattened, and addresses inside the rows (found by the torture tests,
// T06 and T03's A12: rows are separate typed arrays, and the flat view read past the first one)
fn main() {
    let m = [[1f32, 2., 3.], [4., 5., 6.]];
    let f = m.as_flattened(); println!("{} {} {:?}", f.len(), f[4], f);
    let r: &[f32; 6] = unsafe { &*(&m as *const [[f32; 3]; 2] as *const [f32; 6]) }; println!("{:?}", r);
    let mut g = [[0u8; 2]; 3];
    for (i, x) in g.as_flattened_mut().iter_mut().enumerate() { *x = i as u8 * 10; }
    println!("{:?}", g);
    let v: Vec<[u16; 2]> = vec![[1, 2], [3, 4], [5, 6]];
    println!("{:?} {:?}", v.as_flattened(), v.as_flattened().chunks(3).collect::<Vec<_>>());
    let p = m.as_ptr() as *const f32; println!("{}", unsafe { *p.add(5) });
    let b = &m as *const _ as usize; println!("{}", &m[1][2] as *const f32 as usize - b);
}
