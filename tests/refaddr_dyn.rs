// A reference whose address is needed, through a `dyn` method: every implementation of the method for a type made
// into a `dyn` shares one form, so the reference keeps its pointer (docs/ADDRESSES.md step 5; before, docs/REFERENCES.md
// left this refused loudly).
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
