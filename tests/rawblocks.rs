// Numbers and structs in alloc'ed blocks (found by the torture tests, T01): a sort over an alloc'ed [u64], which keeps
// an element in a local and copies it back (the copy went to the block's object slots, not its bytes), and a block
// of structs grown by realloc (`p as *mut u8` gave a copy of one struct's bytes, not the block)
mod sort {
    use std::alloc::{alloc, dealloc, Layout};
    pub fn main() {
        unsafe {
            let l = Layout::array::<u64>(12).unwrap();
            let p = alloc(l) as *mut u64;
            for i in 0..12 { p.add(i).write(((i * 7) % 12) as u64); }
            let s = std::slice::from_raw_parts_mut(p, 12);
            println!("{:?}", s);
            s.sort_unstable();
            println!("{:?}", s);
            s.reverse(); s.swap(0, 11);
            println!("{:?}", s);
            let q = alloc(Layout::array::<u32>(5).unwrap()) as *mut u32;
            for i in 0..5 { q.add(i).write(5 - i as u32); }
            let t = std::slice::from_raw_parts_mut(q, 5); t.sort(); println!("{:?}", t);
            dealloc(p as *mut u8, l);
        }
    }
}
mod grow {
    use std::alloc::{alloc, realloc, Layout};
    #[derive(Debug, Clone, Copy)] struct P { x: i32, y: f64 }
    pub fn main() {
        unsafe {
            let mut cap = 1usize; let mut len = 0usize;
            let mut p = alloc(Layout::array::<P>(cap).unwrap()) as *mut P;
            for i in 0..5 {
                if len == cap { let old = Layout::array::<P>(cap).unwrap(); cap *= 2; p = realloc(p as *mut u8, old, Layout::array::<P>(cap).unwrap().size()) as *mut P; }
                p.add(len).write(P { x: i, y: i as f64 / 2.0 }); len += 1;
            }
            let s = std::slice::from_raw_parts_mut(p, len);
            s[0].x = -1;
            println!("{:?}", s);
        }
    }
}
fn main() { sort::main(); grow::main(); }
