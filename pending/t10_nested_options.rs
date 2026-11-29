// T10 (docs/TORTURE.md): nested nullability: Option<Option<Option<bool>>>, Option<Option<&T>>, Option<Option<Box<T>>>, Result<Option<Box<T>>, ()>, Option<Result<..>>, Option<Option<char>>, Option<Option<Ordering>>: every value built, matched, compared, sorted, transposed, flattened, stored in containers, and transmuted to u8/u32 where every byte is initialized
use std::cmp::Ordering;
use std::fmt::Debug;
use std::mem::{size_of, transmute};

type O3 = Option<Option<Option<bool>>>;

#[derive(Debug, Clone, PartialEq)]
struct Item {
    id: u32,
    name: String,
}

fn all_o3() -> Vec<O3> {
    vec![None, Some(None), Some(Some(None)), Some(Some(Some(false))), Some(Some(Some(true)))]
}

fn describe(o: O3) -> &'static str {
    match o {
        None => "None",
        Some(None) => "Some(None)",
        Some(Some(None)) => "Some(Some(None))",
        Some(Some(Some(false))) => "false",
        Some(Some(Some(true))) => "true",
    }
}

#[inline(never)]
fn depth(o: &O3) -> u32 {
    match o {
        None => 0,
        Some(x) => {
            1 + match x {
                None => 0,
                Some(y) => 1 + y.is_some() as u32,
            }
        }
    }
}

fn triple_bool() {
    println!("-- Option<Option<Option<bool>>>");
    println!("sizes {} {} {}", size_of::<Option<bool>>(), size_of::<Option<Option<bool>>>(), size_of::<O3>());
    for o in all_o3() {
        let byte: u8 = unsafe { transmute(o) };
        let back: O3 = unsafe { transmute(byte) };
        let flat = o.flatten().flatten();
        println!("{:?} = {} depth {} byte {} back {:?} flat {:?} is_some {} unwrap_or {:?}", o, describe(o), depth(&o), byte, back, flat, o.is_some(), o.unwrap_or(Some(Some(true))));
    }
    // decode the valid bytes in another order
    let mut valid: Vec<u8> = all_o3().into_iter().map(|o| unsafe { transmute::<O3, u8>(o) }).collect();
    valid.sort_unstable();
    for &b in &valid {
        let o: O3 = unsafe { transmute(b) };
        print!("{b}:{} ", describe(o));
    }
    println!();
    let nb: u8 = unsafe { transmute(None::<bool>) };
    let nnb: u8 = unsafe { transmute(None::<Option<bool>>) };
    let snb: u8 = unsafe { transmute(Some(None::<bool>)) };
    let ob: Option<bool> = unsafe { transmute(nb) };
    let oob: Option<Option<bool>> = unsafe { transmute(snb) };
    println!("bytes {nb} {nnb} {snb}: {:?} {:?}", ob, oob);
    let mut v = all_o3();
    v.reverse();
    v.push(Some(None));
    v.push(None);
    v.sort();
    println!("sorted {:?}", v);
    v.dedup();
    println!("dedup {:?}", v);
    let max = v.iter().max().unwrap();
    let min = v.iter().min().unwrap();
    println!("max {:?} min {:?} cmp {:?}", max, min, Some(None::<Option<bool>>).cmp(&Some(Some(None))));
    // in-place changes through &mut at each level
    let mut o: O3 = Some(Some(Some(false)));
    if let Some(Some(Some(b))) = o.as_mut() {
        *b = !*b;
    }
    println!("flip {:?}", o);
    if let Some(inner) = o.as_mut() {
        *inner = None;
    }
    println!("inner cleared {:?}", o);
    if let Some(inner) = o.as_mut() {
        inner.get_or_insert(Some(true));
    }
    println!("refilled {:?}", o);
    o.as_mut().unwrap().as_mut().unwrap().take();
    println!("innermost taken {:?}", o);
    let t = o.take();
    println!("taken {:?} left {:?}", t, o);
    // a struct of them and an array of them as bytes
    let arr: [O3; 5] = [None, Some(Some(Some(true))), Some(None), Some(Some(None)), Some(Some(Some(false)))];
    let bytes: [u8; 5] = unsafe { transmute(arr) };
    println!("array bytes {:?}", bytes);
    let mut bytes2 = bytes;
    bytes2.reverse();
    let arr2: [O3; 5] = unsafe { transmute(bytes2) };
    println!("reversed {:?}", arr2.map(describe));
}

fn nested_refs() {
    println!("-- Option<Option<&T>>");
    println!("size {} {}", size_of::<Option<&u32>>(), size_of::<Option<Option<&u32>>>());
    let x = 5u32;
    let vals: [Option<Option<&u32>>; 3] = [None, Some(None), Some(Some(&x))];
    for v in &vals {
        let d = match v {
            None => "outer None".to_string(),
            Some(None) => "inner None".to_string(),
            Some(Some(r)) => format!("value {}", r),
        };
        println!("{:?}: {} flatten {:?} copied {:?}", v, d, v.flatten(), v.map(|i| i.copied()));
    }
    // the same distinction through a map lookup returning Option<&Option<&T>>
    let table: Vec<Option<&u32>> = vec![Some(&x), None];
    for k in 0..3 {
        let got: Option<&Option<&u32>> = table.get(k);
        println!("get({k}) = {:?} -> {}", got, match got {
            None => "no entry",
            Some(None) => "entry without value",
            Some(Some(_)) => "entry with value",
        });
    }
    let mut oo: Option<Option<&u32>> = Some(None);
    println!("is_some {} flatten none {}", oo.is_some(), oo.flatten().is_none());
    if let Some(inner) = oo.as_mut() {
        *inner = Some(&x);
    }
    println!("after {:?}", oo);
    oo = None;
    println!("cleared {:?} {}", oo, oo == Some(None));
}

fn nested_boxes() {
    println!("-- Option<Option<Box<Item>>>, Result<Option<Box<Item>>, ()>");
    println!("sizes {} {} {}", size_of::<Option<Option<Box<Item>>>>(), size_of::<Result<Option<Box<Item>>, ()>>(), size_of::<Option<Result<Option<Box<Item>>, ()>>>());
    let mk = |id: u32| Box::new(Item { id, name: format!("item{id}") });
    let mut v: Vec<Option<Option<Box<Item>>>> = vec![Some(Some(mk(1))), None, Some(None), Some(Some(mk(2)))];
    for o in v.iter_mut() {
        match o {
            Some(Some(b)) => b.id *= 10,
            Some(slot @ None) => *slot = Some(mk(99)),
            None => *o = Some(None),
        }
    }
    println!("{:?}", v);
    let rs: Vec<Result<Option<Box<Item>>, ()>> = vec![Ok(Some(mk(3))), Ok(None), Err(()), Ok(Some(mk(4)))];
    for r in &rs {
        let t: Option<Result<&Box<Item>, &()>> = r.as_ref().map(|o| o.as_ref()).transpose();
        println!("{:?} is_ok {} transpose {:?}", r, r.is_ok(), t.map(|x| x.map(|b| b.id)));
    }
    let transposed: Vec<Option<Result<Box<Item>, ()>>> = rs.into_iter().map(|r| r.transpose()).collect();
    println!("{:?}", transposed);
    let back: Vec<Result<Option<Box<Item>>, ()>> = transposed.into_iter().map(|o| o.transpose()).collect();
    println!("{:?}", back);
    let collected: Result<Vec<Option<Box<Item>>>, ()> = back.into_iter().collect();
    println!("collect {:?}", collected);
    let goods: Vec<Result<Option<Box<Item>>, ()>> = vec![Ok(None), Ok(Some(mk(5)))];
    let c2: Result<Vec<Option<Box<Item>>>, ()> = goods.into_iter().collect();
    println!("collect {:?}", c2);
    let mut r: Result<Option<Box<Item>>, ()> = Ok(None);
    if let Ok(o) = r.as_mut() {
        o.replace(mk(6));
    }
    if let Ok(Some(b)) = r.as_mut() {
        b.name.push('!');
    }
    println!("{:?}", r);
    let flat: Option<Box<Item>> = r.ok().flatten();
    println!("flat {:?}", flat.map(|b| b.name));
    let nested: Option<Result<Option<Box<Item>>, ()>> = Some(Ok(None));
    let nested2: Option<Result<Option<Box<Item>>, ()>> = None;
    let nested3: Option<Result<Option<Box<Item>>, ()>> = Some(Err(()));
    for n in [nested, nested2, nested3] {
        println!("{:?} -> {}", n, match n {
            None => 0,
            Some(Err(())) => 1,
            Some(Ok(None)) => 2,
            Some(Ok(Some(_))) => 3,
        });
    }
}

fn byte_layouts() {
    println!("-- transmutes where every byte is initialized");
    let ords = [None, Some(Ordering::Less), Some(Ordering::Equal), Some(Ordering::Greater)];
    for o in ords {
        let b: u8 = unsafe { transmute(o) };
        println!("Option<Ordering> {:?} = {}", o, b as i8);
    }
    let oos: [Option<Option<Ordering>>; 3] = [None, Some(None), Some(Some(Ordering::Greater))];
    for o in oos {
        let b: u8 = unsafe { transmute(o) };
        let back: Option<Option<Ordering>> = unsafe { transmute(b) };
        println!("Option<Option<Ordering>> {:?} = {} back {:?}", o, b as i8, back);
    }
    let chars: [Option<Option<char>>; 4] = [None, Some(None), Some(Some('a')), Some(Some('\u{10FFFF}'))];
    for c in chars {
        let w: u32 = unsafe { transmute(c) };
        let back: Option<Option<char>> = unsafe { transmute(w) };
        println!("Option<Option<char>> {:?} = {:#x} back {:?}", c, w, back);
    }
    let rb: [Result<bool, ()>; 3] = [Ok(false), Ok(true), Err(())];
    for r in rb {
        println!("Result<bool, ()> {:?} = {}", r, unsafe { transmute::<_, u8>(r) });
    }
    let ru: [Result<(), bool>; 3] = [Ok(()), Err(false), Err(true)];
    for r in ru {
        println!("Result<(), bool> {:?} = {}", r, unsafe { transmute::<_, u8>(r) });
    }
    let units: [Option<Option<()>>; 3] = [None, Some(None), Some(Some(()))];
    for u in units {
        println!("Option<Option<()>> {:?} = {}", u, unsafe { transmute::<_, u8>(u) });
    }
    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Tri {
        A,
        B,
        C,
    }
    let ts: [Option<Option<Tri>>; 5] = [None, Some(None), Some(Some(Tri::A)), Some(Some(Tri::B)), Some(Some(Tri::C))];
    let bytes: [u8; 5] = unsafe { transmute(ts) };
    println!("Option<Option<Tri>> bytes {:?}", bytes);
    let back: [Option<Option<Tri>>; 5] = unsafe { transmute(bytes) };
    println!("back equal {}", back == ts);
}

fn generic_layers<T: Debug + Clone + PartialEq>(v: T) {
    let layers: Vec<Option<Option<T>>> = vec![None, Some(None), Some(Some(v.clone()))];
    let s: Vec<String> = layers.iter().map(|o| format!("{:?}/{}", o, o.as_ref().is_some_and(|i| i.is_some()))).collect();
    let eq = layers[2] == Some(Some(v));
    println!("  {} eq {}", s.join(" "), eq);
}

fn generics() {
    println!("-- the same layers over several payloads");
    generic_layers(true);
    generic_layers(0u8);
    generic_layers(u64::MAX);
    generic_layers(Some(1i32));
    generic_layers(None::<i32>);
    generic_layers(Box::new(7u16));
    generic_layers(String::from("s"));
    generic_layers(());
    generic_layers(Some(Some(false)));
    generic_layers(&5u32);
    generic_layers(Ok::<Option<u8>, ()>(None));
}

fn main() {
    triple_bool();
    nested_refs();
    nested_boxes();
    byte_layouts();
    generics();
}
