// TypeIds that the program never writes in place: in the JS output one array per type, shared by every copy (rep.rs
// `type_id_writes`). Structs holding them are copied, cloned, moved, swapped and sorted (all of which replace the
// TypeId field rather than write into it), and compared and downcast after. Prints outcomes only: the ids
// themselves are hashes that can differ between targets.
use std::any::{Any, TypeId};
use std::fmt::Debug;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Tagged { t: TypeId, n: u32 }
#[derive(Clone, Debug)]
struct Holder { t: TypeId, name: String, inner: Option<Tagged> }

fn tag<T: 'static>(n: u32) -> Tagged { Tagged { t: TypeId::of::<T>(), n } }
fn kind(t: TypeId) -> &'static str {
    if t == TypeId::of::<u8>() { "u8" } else if t == TypeId::of::<String>() { "String" } else if t == TypeId::of::<Vec<u32>>() { "Vec<u32>" } else if t == TypeId::of::<()>() { "()" } else { "?" }
}

fn main() {
    // copies of a struct, then the original changed field by field and as a whole
    let mut a = tag::<u8>(1);
    let b = a;
    a = tag::<String>(2);
    let c = Tagged { n: 3, ..a };
    println!("{} {} {} {}", kind(a.t), kind(b.t), kind(c.t), a == c);

    // swapped and replaced as wholes (pointers to the structs, never to a TypeId)
    let (mut x, mut y) = (tag::<u8>(10), tag::<Vec<u32>>(20));
    std::mem::swap(&mut x, &mut y);
    let old = std::mem::replace(&mut x, tag::<()>(30));
    println!("{} {} {}", kind(x.t), kind(y.t), kind(old.t));

    // in a Vec: pushed, sorted by another field, cloned, popped
    let mut v = vec![tag::<String>(3), tag::<u8>(1), tag::<()>(2)];
    v.sort_by_key(|t| t.n);
    let w = v.clone();
    v.reverse();
    let last = v.pop().unwrap();
    println!("{:?} {:?} {}", w.iter().map(|t| kind(t.t)).collect::<Vec<_>>(), v.iter().map(|t| kind(t.t)).collect::<Vec<_>>(), kind(last.t));

    // nested and optional, cloned
    let h = Holder { t: TypeId::of::<Vec<u32>>(), name: "h".into(), inner: Some(tag::<u8>(7)) };
    let mut h2 = h.clone();
    h2.inner = Some(tag::<String>(8));
    h2.t = TypeId::of::<()>();
    println!("{} {} {} {} {}", kind(h.t), kind(h.inner.unwrap().t), kind(h2.t), kind(h2.inner.unwrap().t), h.name);

    // through Any and dyn Debug
    let things: Vec<Box<dyn Any>> = vec![Box::new(5u8), Box::new(String::from("s")), Box::new(tag::<()>(1))];
    let kinds: Vec<&str> = things.iter().map(|t| if t.is::<u8>() { "u8" } else if t.is::<String>() { "String" } else if let Some(g) = t.downcast_ref::<Tagged>() { kind(g.t) } else { "?" }).collect();
    let d: Box<dyn Debug> = Box::new(tag::<u8>(4));
    println!("{:?} {}", kinds, format!("{d:?}").starts_with("Tagged { t: TypeId("));
}
