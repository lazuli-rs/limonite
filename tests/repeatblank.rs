// `[MaybeUninit::uninit(); N]` of a type kept as objects (array::map builds its result this way): each element is a
// blank of its own, never a clone of a blank whose fields hold nothing yet.
use std::collections::BTreeMap;
use std::mem::MaybeUninit;
fn main() {
    let a = [(1u8, 1)].map(|(k, v)| (k.to_string(), v));
    println!("{:?}", a);
    let b = [1u8, 2, 3].map(|k| k.to_string());
    println!("{:?}", b);
    let m = BTreeMap::from([(1u8, 1), (2, 4)].map(|(k, v)| (k.to_string(), v)));
    println!("{m:?}");
    let mut slots: [MaybeUninit<(String, Vec<u8>)>; 3] = [const { MaybeUninit::uninit() }; 3];
    for (i, s) in slots.iter_mut().enumerate() { s.write((i.to_string(), vec![i as u8; i])); }
    let got: Vec<(String, Vec<u8>)> = slots.into_iter().map(|s| unsafe { s.assume_init() }).collect();
    println!("{got:?}");
    let r = [Ok::<u8, String>(1), Err("e".into())].map(|r| r.map(|v| v.to_string()));
    println!("{r:?}");
}
