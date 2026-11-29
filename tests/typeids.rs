// TypeIds copied, stored, swapped, overwritten, hashed, ordered and compared (a copy of a TypeId may be the same
// array in the JS output: nothing writes into one in place). Prints outcomes only: the ids themselves are hashes
// that can differ between targets.
use std::any::{Any, TypeId};
use std::collections::{BTreeSet, HashMap, HashSet};

#[derive(Clone, Copy, Debug)]
struct Tagged { t: TypeId, n: u32 }
#[derive(Clone)]
enum Slot { Empty, Typed(TypeId, String) }

fn id_of<T: 'static>(_: &T) -> TypeId { TypeId::of::<T>() }

fn main() {
    // a copy, then the original assigned: the copy keeps its value
    let mut a = Tagged { t: TypeId::of::<u8>(), n: 1 };
    let b = a;
    a.t = TypeId::of::<u16>();
    a.n = 2;
    println!("{} {} {} {}", b.t == TypeId::of::<u8>(), a.t == TypeId::of::<u16>(), a.t == b.t, b.n);

    // swapped, and written through a pointer
    let (mut x, mut y) = (TypeId::of::<String>(), TypeId::of::<Vec<u8>>());
    std::mem::swap(&mut x, &mut y);
    println!("{} {}", x == TypeId::of::<Vec<u8>>(), y == TypeId::of::<String>());
    let p: *mut TypeId = &mut x;
    unsafe { p.write(TypeId::of::<bool>()) };
    println!("{} {}", x == TypeId::of::<bool>(), y == TypeId::of::<String>());

    // in arrays, Options and enums, cloned
    let arr = [TypeId::of::<i32>(); 3];
    let mut arr2 = arr;
    arr2[1] = TypeId::of::<i64>();
    println!("{} {} {}", arr[1] == TypeId::of::<i32>(), arr2[1] == TypeId::of::<i64>(), arr2[0] == arr[0]);
    let o = Some(TypeId::of::<char>());
    let s = Slot::Typed(TypeId::of::<f64>(), "f".into());
    let s2 = s.clone();
    let same = match (&s, &s2) { (Slot::Typed(p, _), Slot::Typed(q, _)) => p == q, _ => false };
    println!("{} {} {}", o == Some(TypeId::of::<char>()), same, matches!(Slot::Empty, Slot::Empty));

    // hashed and ordered
    let ids = [TypeId::of::<u8>(), TypeId::of::<u16>(), TypeId::of::<u8>(), TypeId::of::<String>(), TypeId::of::<u16>()];
    let set: HashSet<TypeId> = ids.iter().copied().collect();
    let tree: BTreeSet<TypeId> = ids.iter().copied().collect();
    let mut sorted = ids.to_vec();
    sorted.sort();
    sorted.dedup();
    let mut names: HashMap<TypeId, &str> = HashMap::new();
    names.insert(TypeId::of::<u8>(), "u8");
    names.insert(TypeId::of::<String>(), "String");
    println!("{} {} {} {:?} {:?}", set.len(), tree.len(), sorted.len(), names.get(&TypeId::of::<String>()), names.get(&TypeId::of::<u16>()));

    // through Any, and a TypeId taken from a value
    let things: Vec<Box<dyn Any>> = vec![Box::new(5u32), Box::new("five"), Box::new(Tagged { t: TypeId::of::<()>(), n: 5 })];
    for t in &things {
        let kind = if t.is::<u32>() { "u32" } else if t.is::<&str>() { "str" } else if let Some(g) = t.downcast_ref::<Tagged>() { if g.t == TypeId::of::<()>() { "tagged()" } else { "tagged?" } } else { "?" };
        print!("{kind} ");
    }
    println!("{}", id_of(&1.5f32) == TypeId::of::<f32>());
}
