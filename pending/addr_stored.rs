// A reference to an element stored in memory (a Vec<&P>) and read back before its address is taken: the analysis
// follows references through locals, calls and local aggregates, not through memory, so it arrives as the object
// itself and gets the object's own address, silently (docs/ADDRESSES.md, "Left out"; ROADMAP.md). A per-type pointer
// form for such references would fix it.
struct P { x: u32, y: u32 }
fn main() {
    let ps = vec![P { x: 1, y: 2 }, P { x: 3, y: 4 }, P { x: 5, y: 6 }];
    let refs: Vec<&P> = vec![&ps[2], &ps[1]];
    let base = ps.as_ptr() as usize;
    println!("{} {}", (refs[0] as *const P as usize - base) / 8, (refs[1] as *const P as usize - base) / 8);
    println!("{}", refs[0].x + refs[1].y);
}
