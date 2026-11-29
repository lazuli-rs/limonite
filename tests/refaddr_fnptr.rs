// A reference whose address is needed, through a function pointer: every function made into a pointer of that type
// shares one form, so the reference keeps its pointer (docs/ADDRESSES.md step 5; before, docs/REFERENCES.md left this
// refused loudly).
fn offset_in(base: &[u32], r: &u32) -> isize { (r as *const u32 as isize - base.as_ptr() as isize) / 4 }

fn main() {
    let v = vec![5u32, 9, 2];
    let f: fn(&[u32], &u32) -> isize = offset_in;
    println!("{}", f(&v, &v[2]));
}
