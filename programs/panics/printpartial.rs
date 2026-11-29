// print! of a Display that returns Err partway: what std's line-buffered stdout had flushed (the text up to the last
// newline before the failure), then std's panic (rt.js `$print`).
use std::fmt::{self, Display};
struct Bad;
impl Display for Bad { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { f.write_str("part")?; Err(fmt::Error) } }
fn main() {
    println!("before");
    println!("one\ntwo {} three", Bad);
}
