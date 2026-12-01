// References to elements stored in memory (a Vec<&P>) and read back before their addresses are taken: the analysis
// doesn't follow memory, so each arrives as the object itself; where it sits was recorded when the reference was made
// (docs/STORED.md, rt.js $slot), and its address is that slot's.
struct P { x: u32, y: u32 }
fn main() {
    let ps = vec![P { x: 1, y: 2 }, P { x: 3, y: 4 }, P { x: 5, y: 6 }];
    let refs: Vec<&P> = vec![&ps[2], &ps[1]];
    let base = ps.as_ptr() as usize;
    println!("{} {}", (refs[0] as *const P as usize - base) / 8, (refs[1] as *const P as usize - base) / 8);
    println!("{}", refs[0].x + refs[1].y);
}
