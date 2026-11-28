// Enums whose dataless variant lives in the payload's unused values, transmuted to and from their bytes.
use std::mem::transmute;
use std::ops::ControlFlow;
fn main() {
    let cs: [ControlFlow<bool>; 3] = [ControlFlow::Break(false), ControlFlow::Break(true), ControlFlow::Continue(())];
    let bytes: Vec<u8> = cs.iter().map(|c| unsafe { transmute::<ControlFlow<bool>, u8>(*c) }).collect();
    let back: Vec<ControlFlow<bool>> = bytes.iter().map(|b| unsafe { transmute::<u8, ControlFlow<bool>>(*b) }).collect();
    let ob: [Option<bool>; 3] = [Some(true), None, Some(false)];
    let obb: Vec<u8> = ob.iter().map(|o| unsafe { transmute::<Option<bool>, u8>(*o) }).collect();
    let oc: [Option<char>; 2] = [Some('é'), None];
    let ocb: Vec<u32> = oc.iter().map(|o| unsafe { transmute::<Option<char>, u32>(*o) }).collect();
    let ocback: Vec<Option<char>> = ocb.iter().map(|x| unsafe { transmute::<u32, Option<char>>(*x) }).collect();
    println!("{bytes:?} {back:?} {obb:?} {ocb:?} {ocback:?}");
}
