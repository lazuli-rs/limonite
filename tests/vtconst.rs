// Calls through a constant table of function pointers, inside a struct whose fields become variables: the calls have
// effects and must stay (they were once taken for enum constructors, which have none).
use std::cell::Cell;
struct Vt { bump: fn(&Cell<u32>, u32), name: &'static str }
fn bump(c: &Cell<u32>, n: u32) { c.set(c.get() + n) }
fn twice(c: &Cell<u32>, n: u32) { c.set(c.get() + 2 * n) }
static ONE: Vt = Vt { bump, name: "one" };
static TWO: Vt = Vt { bump: twice, name: "two" };
struct Handle<'a> { vt: &'static Vt, c: &'a Cell<u32>, n: u32 }
impl Drop for Handle<'_> { fn drop(&mut self) { (self.vt.bump)(self.c, self.n) } }
fn main() {
    let c = Cell::new(0);
    {
        let h = Handle { vt: &ONE, c: &c, n: 3 };
        (h.vt.bump)(h.c, 1);
        drop(h);
    }
    let h2 = Handle { vt: &TWO, c: &c, n: 5 };
    println!("{} {}", h2.vt.name, c.get());
    drop(h2);
    println!("{}", c.get());
}
