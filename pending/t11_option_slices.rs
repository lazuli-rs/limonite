// T11 (docs/TORTURE.md): Option::as_slice/as_mut_slice over direct, BigInt, aggregate, nullable (Box, &str, NonZero) and nested payloads, in locals, fields, arrays and Vecs (core's `byte_add(offset_of!(Self, Some.0))`), with pointer identity checks; <[_; N]>::from_fn over several element types; filter_map().next_chunk() including the Err remainder
#![feature(iter_next_chunk)]
use std::fmt::Debug;
use std::num::NonZeroU8;
use std::ptr;

#[derive(Debug, Clone, PartialEq, Default)]
struct Pt {
    x: i32,
    y: i32,
}

#[derive(Debug, Default)]
struct Holder {
    a: Option<u32>,
    b: Option<Pt>,
    c: Option<Box<Pt>>,
    d: Option<u64>,
}

#[inline(never)]
fn view<T: Debug>(label: &str, o: &Option<T>) {
    let s = o.as_slice();
    let same = match o {
        Some(v) => ptr::eq(s.as_ptr(), v),
        None => s.is_empty(),
    };
    println!("  {label}: {:?} len {} same place {}", s, s.len(), same);
}

#[inline(never)]
fn bump_all<T>(o: &mut Option<T>, f: impl Fn(&mut T)) -> usize {
    let s = o.as_mut_slice();
    for x in s.iter_mut() {
        f(x);
    }
    s.len()
}

fn slices() {
    println!("-- as_slice");
    view("u8", &Some(7u8));
    view("u32", &Some(0xdead_beefu32));
    view("u64", &Some(u64::MAX));
    view("i128", &Some(-1i128));
    view("f64", &Some(-0.5f64));
    view("char", &Some('é'));
    view("bool", &Some(true));
    view("Pt", &Some(Pt { x: 1, y: 2 }));
    view("Box<Pt>", &Some(Box::new(Pt { x: 3, y: 4 })));
    view("&str", &Some("hello"));
    view("String", &Some(String::from("owned")));
    view("NonZeroU8", &NonZeroU8::new(9));
    view("[u8; 3]", &Some([1u8, 2, 3]));
    view("Option<bool>", &Some(None::<bool>));
    view("Option<Option<bool>>", &Some(Some(Some(false))));
    view("Vec<u16>", &Some(vec![1u16, 2]));
    view("()", &Some(()));
    view("None u32", &None::<u32>);
    view("None Box", &None::<Box<Pt>>);
    view("None &str", &None::<&str>);
    view("None Pt", &None::<Pt>);
    view("None NonZeroU8", &None::<NonZeroU8>);
}

fn mut_slices() {
    println!("-- as_mut_slice");
    let mut a = Some(5u32);
    let n = bump_all(&mut a, |x| *x *= 3);
    println!("u32 {n} {:?}", a);
    let mut w = Some(1u64 << 63);
    bump_all(&mut w, |x| *x = x.wrapping_add(x.wrapping_sub(1)));
    println!("u64 {:?}", w);
    let mut p = Some(Pt { x: 1, y: 1 });
    p.as_mut_slice()[0].x = 10;
    bump_all(&mut p, |q| q.y -= 5);
    println!("Pt {:?}", p);
    let mut b = Some(Box::new(Pt { x: 0, y: 0 }));
    b.as_mut_slice()[0].x = 42;
    *b.as_mut_slice()[0] = Pt { x: 7, y: 8 };
    b.as_mut_slice()[0] = Box::new(Pt { x: 9, y: 9 });
    println!("Box {:?}", b);
    let mut s = Some("abc");
    s.as_mut_slice()[0] = "xyz";
    println!("&str {:?}", s);
    let mut nz = NonZeroU8::new(1);
    nz.as_mut_slice()[0] = NonZeroU8::new(200).unwrap();
    println!("NonZeroU8 {:?}", nz);
    let mut st = Some(String::from("grow"));
    st.as_mut_slice()[0].push_str("ing");
    println!("String {:?}", st);
    let mut nested = Some(Some(3i16));
    nested.as_mut_slice()[0] = None;
    println!("nested {:?}", nested);
    let mut none: Option<Pt> = None;
    let n = bump_all(&mut none, |q| q.x = 1);
    println!("None {n} {:?}", none);
    let mut arr = [Some(1u8), None, Some(3)];
    arr[0].as_mut_slice().fill(10);
    arr[1].as_mut_slice().fill(20);
    arr[2].as_mut_slice().copy_from_slice(&[30]);
    println!("array {:?}", arr);
    let mut h = Holder { a: Some(1), b: Some(Pt { x: 2, y: 2 }), c: Some(Box::new(Pt { x: 3, y: 3 })), d: None };
    h.a.as_mut_slice()[0] += 100;
    h.b.as_mut_slice()[0].y = -2;
    h.c.as_mut_slice()[0].x = -3;
    h.d.as_mut_slice().fill(9);
    println!("holder {:?}", h);
    let p1 = h.b.as_slice().as_ptr();
    let p2 = h.b.as_ref().unwrap() as *const Pt;
    println!("field slice points at payload {}", p1 == p2);
    let boxes: Vec<Option<Box<Pt>>> = vec![Some(Box::new(Pt { x: 1, y: 0 })), None, Some(Box::new(Pt { x: 2, y: 0 }))];
    let xs: Vec<i32> = boxes.iter().flat_map(|o| o.as_slice()).map(|b| b.x).collect();
    println!("flat_map {:?}", xs);
    let mut vs: Vec<Option<u64>> = vec![Some(1), None, Some(u64::MAX), None, Some(4)];
    for o in vs.iter_mut() {
        for x in o.as_mut_slice() {
            *x = x.rotate_left(1);
        }
    }
    let total: u64 = vs.iter().flat_map(Option::as_slice).fold(0u64, |a, b| a.wrapping_add(*b));
    println!("vec {:?} total {total}", vs);
    let concat: Vec<char> = [Some('a'), None, Some('ß'), Some('z')].iter().flat_map(|o| o.as_slice().iter().copied()).collect();
    println!("chars {:?}", concat);
}

fn from_fns() {
    println!("-- from_fn");
    let sq: [u32; 8] = std::array::from_fn(|i| (i * i) as u32);
    println!("{:?}", sq);
    let w = std::array::from_fn::<u64, 5, _>(|i| u64::MAX >> (i * 13));
    println!("{:?}", w);
    let strs: [String; 4] = std::array::from_fn(|i| "ab".repeat(i));
    println!("{:?}", strs);
    let grid: [[u8; 3]; 3] = std::array::from_fn(|r| std::array::from_fn(|c| (r * 3 + c) as u8));
    println!("{:?}", grid);
    let boxes: [Option<Box<u32>>; 5] = std::array::from_fn(|i| if i % 2 == 0 { Some(Box::new(i as u32 * 11)) } else { None });
    println!("{:?}", boxes);
    let mut state = 1u32;
    let fib: [u32; 10] = std::array::from_fn(|_| {
        let v = state;
        state = state * 3 % 17;
        v
    });
    println!("stateful {:?} state {state}", fib);
    let pts = std::array::from_fn::<Pt, 3, _>(|i| Pt { x: i as i32, y: -(i as i32) });
    println!("{:?}", pts);
    let units: [(); 3] = std::array::from_fn(|_| ());
    let empty: [String; 0] = std::array::from_fn(|_| unreachable!());
    println!("{:?} {:?}", units, empty);
    let floats: [f32; 4] = std::array::from_fn(|i| 1.0 / (i as f32 + 1.0));
    println!("{:?}", floats);
    let opts: [Option<NonZeroU8>; 4] = std::array::from_fn(|i| NonZeroU8::new(i as u8));
    println!("{:?}", opts);
    let chars: [char; 5] = std::array::from_fn(|i| char::from_u32(0x3b1 + i as u32).unwrap());
    println!("{:?}", chars);
    let nested: [Option<[u16; 2]>; 3] = std::array::from_fn(|i| (i != 1).then(|| [i as u16; 2]));
    println!("{:?}", nested);
}

fn chunks() {
    println!("-- filter_map().next_chunk()");
    let mut it = (0..20).filter_map(|x: i32| (x % 3 == 0).then_some(x * 10));
    let a: [i32; 3] = it.next_chunk().unwrap();
    println!("first {:?}", a);
    let b = it.next_chunk::<2>().unwrap();
    println!("second {:?}", b);
    match it.next_chunk::<5>() {
        Ok(c) => println!("unexpected {:?}", c),
        Err(rest) => println!("remainder {:?} len {}", rest.as_slice(), rest.len()),
    }
    println!("after {:?}", it.next());
    let mut words = "alpha beta gamma delta epsilon zeta eta theta".split(' ').filter_map(|w| (w.len() > 3).then(|| w.to_uppercase()));
    let w: [String; 3] = words.next_chunk().unwrap();
    println!("{:?}", w);
    let rest = words.next_chunk::<5>().unwrap_err();
    let rest: Vec<String> = rest.collect();
    println!("rest {:?}", rest);
    let mut boxes = (1..=7u32).filter_map(|i| (i != 4).then(|| Box::new(Pt { x: i as i32, y: 0 })));
    let bx: [Box<Pt>; 2] = boxes.next_chunk().unwrap();
    let bx2: [Box<Pt>; 2] = boxes.next_chunk().unwrap();
    println!("{:?} {:?}", bx.map(|b| b.x), bx2.map(|b| b.x));
    let left = boxes.next_chunk::<3>().unwrap_err();
    println!("left {:?}", left.map(|b| b.x).collect::<Vec<_>>());
    let zero: [u8; 0] = std::iter::empty::<u8>().next_chunk().unwrap();
    println!("zero {:?}", zero);
    let big = (0u64..).filter_map(|i| i.checked_mul(1 << 40)).map(|v| v | 1);
    let mut big = big;
    let c: [u64; 4] = big.next_chunk().unwrap();
    println!("u64 {:?}", c);
    let opts = [Some(1u8), None, Some(2), None, None, Some(3)];
    let mut flat = opts.iter().filter_map(|o| o.as_ref());
    let got: [&u8; 2] = flat.next_chunk().unwrap();
    let tail = flat.next_chunk::<2>().unwrap_err();
    println!("refs {:?} tail {:?}", got, tail.as_slice());
    let mut slices = opts.iter().map(Option::as_slice).filter(|s| !s.is_empty());
    let sc: [&[u8]; 3] = slices.next_chunk().unwrap();
    println!("slices {:?}", sc);
}

fn main() {
    slices();
    mut_slices();
    from_fns();
    chunks();
}
