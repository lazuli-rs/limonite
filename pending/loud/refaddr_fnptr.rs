// loud: reference to a plain value is not supported
// A reference whose address is needed, through a function pointer: the callee is called from places the analysis
// can't see, so it keeps value form, and the address is refused loudly, as before (docs/REFERENCES.md).
fn offset_in(base: &[u32], r: &u32) -> isize { (r as *const u32 as isize - base.as_ptr() as isize) / 4 }

fn main() {
    let v = vec![5u32, 9, 2];
    let f: fn(&[u32], &u32) -> isize = offset_in;
    println!("{}", f(&v, &v[2]));
}
