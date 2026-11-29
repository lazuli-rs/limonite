// loud: reference to a plain value is not supported
// A reference whose address is needed, through a `dyn` method: the vtable's callers aren't known, so the method keeps
// value form, and the address is refused loudly, as before (docs/REFERENCES.md).
trait Locate { fn offset_in(&self, base: &[u32], r: &u32) -> isize; }
struct ByAddress;
impl Locate for ByAddress {
    fn offset_in(&self, base: &[u32], r: &u32) -> isize { (r as *const u32 as isize - base.as_ptr() as isize) / 4 }
}

fn main() {
    let v = vec![5u32, 9, 2];
    let l: Box<dyn Locate> = Box::new(ByAddress);
    println!("{}", l.offset_in(&v, &v[1]));
}
