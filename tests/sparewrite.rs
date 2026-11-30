// Structs with an array field written into a Vec's spare capacity through a raw pointer, then set_len (semver's
// comparators): the write is a call with an effect (rt.js $inPlaceRaw), kept by the output's dead-code pass
#[derive(Debug, Clone)] struct Id { head: u32, tail: [u8; 4] }
#[derive(Debug, Clone)] struct Cmp { op: u8, pre: Id }
fn fill(out: &mut Vec<Cmp>, depth: usize) -> usize {
    let c = Cmp { op: depth as u8, pre: Id { head: 7, tail: [depth as u8; 4] } };
    if depth == 3 { out.reserve_exact(depth + 1); unsafe { out.as_mut_ptr().add(depth).write(c) }; return depth + 1 }
    let n = fill(out, depth + 1);
    unsafe { out.as_mut_ptr().add(depth).write(c) }
    n
}
fn main() {
    let mut v = Vec::new();
    let n = fill(&mut v, 0);
    unsafe { v.set_len(n) }
    println!("{:?}", v);
    let p = &v[0] as *const Cmp; println!("{}", p.is_null());
}
