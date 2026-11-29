// T24 (docs/TORTURE.md): tagged pointers: map_addr/with_addr tags in the low bits, expose_provenance and with_exposed_provenance round trips, over locals, array and Vec elements, fields, Boxes and Rc
use std::mem::align_of;
use std::ptr::{self, NonNull};
use std::rc::Rc;

#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(align(8))]
struct Cell8 { a: u32, b: u16 }

#[derive(Debug, Clone, Copy)]
#[repr(align(8))]
struct A8(u64);

#[derive(Debug)]
#[repr(align(8))]
struct Obj { id: u64, name: String, val: i32 }

const MASK: usize = 7;

fn tag<T>(p: *mut T, t: usize) -> *mut T { assert!(t <= MASK && align_of::<T>() > MASK); p.map_addr(|a| a | t) }
fn untag<T>(p: *mut T) -> (*mut T, usize) { (p.map_addr(|a| a & !MASK), p.addr() & MASK) }

// a tagged word holding either a small integer (low bit 1) or an exposed pointer to an Obj (low bit 0, two tag bits above)
#[derive(Clone, Copy)]
struct Word(usize);
impl Word {
    fn int(v: u32) -> Word { Word(((v as usize) << 1) | 1) }
    fn obj(b: Box<Obj>, kind: usize) -> Word {
        let a = Box::into_raw(b).expose_provenance();
        assert_eq!(a & MASK, 0);
        Word(a | (kind << 1))
    }
    fn show(self) -> String {
        if self.0 & 1 == 1 { return format!("int {}", self.0 >> 1); }
        let p: *const Obj = ptr::with_exposed_provenance(self.0 & !MASK);
        let o = unsafe { &*p };
        format!("obj kind {} {} {:?} {}", (self.0 >> 1) & 3, o.id, o.name, o.val)
    }
    fn bump(self) {
        if self.0 & 1 == 0 {
            let p: *mut Obj = ptr::with_exposed_provenance_mut(self.0 & !MASK);
            unsafe { (*p).val = (*p).val.wrapping_mul(-3); (*p).name.push('+'); }
        }
    }
    fn free(self) {
        if self.0 & 1 == 0 {
            let b = unsafe { Box::from_raw(ptr::with_exposed_provenance_mut::<Obj>(self.0 & !MASK)) };
            println!("free {} {}", b.id, b.name);
        }
    }
}

fn main() {
    // a local, tagged with every tag, read and written through the untagged pointer
    // (u64 is 8-aligned on wasm32, 4 on i686: two tag bits fit either)
    let mut x = 0x0123_4567_89ab_cdefu64;
    let px: *mut u64 = &mut x;
    println!("u64 aligned {}", px.addr() % align_of::<u64>() == 0);
    for t in 0..=3usize {
        let tp = px.map_addr(|a| a | t);
        let (p, got) = (tp.map_addr(|a| a & !3), tp.addr() & 3);
        unsafe { *p = (*p).rotate_left(8) ^ t as u64; }
        println!("local tag {t} -> {got} same {} addr diff {} value {:#x}", p == px, tp.addr() - px.addr(), unsafe { *p });
    }
    println!("x {x:#x}");

    // an array of 8-aligned values: tag each element's pointer, keep them, then untag and walk
    let mut arr = [Cell8 { a: 1, b: 10 }, Cell8 { a: 2, b: 20 }, Cell8 { a: 3, b: 30 }, Cell8 { a: 4, b: 40 }, Cell8 { a: 5, b: 50 }];
    let base: *mut Cell8 = arr.as_mut_ptr();
    let tagged: Vec<*mut Cell8> = (0..5).map(|i| tag(unsafe { base.add(i) }, (i * 3) & MASK)).collect();
    for (i, &tp) in tagged.iter().enumerate() {
        let (p, t) = untag(tp);
        unsafe { (*p).a *= 100; (*p).b += t as u16; }
        // differences between element addresses, not the addresses themselves
        println!("elem {i} tag {t} offset {} index back {}", p.addr() - base.addr(), unsafe { p.offset_from(base) });
    }
    println!("arr {:?}", arr);
    // with_addr: move a tagged pointer of one element to another element's address
    let p0 = tagged[0];
    let moved = p0.with_addr(base.addr() + 2 * size_of::<Cell8>() + 5);
    let (p2, t2) = untag(moved);
    println!("with_addr -> {:?} tag {t2} ordered {} {}", unsafe { *p2 }, p2 > base, untag(tagged[4]).0 > p2);
    // pointer arithmetic on a tagged pointer, then untag (the tag survives byte offsets that are multiples of the alignment)
    let walked = unsafe { tagged[1].byte_add(2 * size_of::<Cell8>()) };
    let (pw, tw) = untag(walked);
    println!("walked {:?} tag {tw}", unsafe { *pw });

    // the same over a Vec, a field, and a Box
    let mut v: Vec<A8> = (0..8).map(|i| A8(1u64 << (i * 8))).collect();
    let vp = v.as_mut_ptr();
    let tags: Vec<*mut A8> = (0..8).map(|i| unsafe { vp.add(i) }.map_addr(|a| a | (i & 7))).collect();
    let mut sum = 0u64;
    for (i, tp) in tags.iter().enumerate().rev() {
        let t = tp.addr() & 7;
        let p = tp.map_addr(|a| a & !7);
        sum = sum.wrapping_add(unsafe { (*p).0 }).rotate_left(t as u32);
        unsafe { (*p).0 = !(*p).0; }
        assert_eq!(t, i);
    }
    println!("vec sum {sum:#x} {:x?}", v);

    let mut o = Obj { id: 7, name: "seven".into(), val: 12 };
    let fp: *mut u64 = &raw mut o.id;
    let tf = fp.map_addr(|a| a | 2);
    let (pf, tg) = (tf.map_addr(|a| a & !3), tf.addr() & 3);
    unsafe { *pf += 1000; }
    let op: *const Obj = &o;
    println!("field tag {tg} id {} field offset from obj {}", o.id, pf.addr().wrapping_sub(op.addr()) == std::mem::offset_of!(Obj, id));

    let b = Box::new(Cell8 { a: 99, b: 9 });
    let bp = Box::into_raw(b);
    let tb = NonNull::new(bp).unwrap().map_addr(|a| a.checked_add(6).unwrap().try_into().unwrap());
    let back = tb.map_addr(|a| (a.get() & !MASK).try_into().unwrap());
    println!("nonnull tag {} back eq {} {:?}", tb.addr().get() & MASK, back.as_ptr() == bp, unsafe { *back.as_ptr() });
    drop(unsafe { Box::from_raw(back.as_ptr()) });

    // exposed provenance: integers become pointers again, through tags and an int/pointer union of words
    let mut words = vec![
        Word::int(5),
        Word::obj(Box::new(Obj { id: 1, name: "one".into(), val: 1 }), 0),
        Word::obj(Box::new(Obj { id: 2, name: "two".into(), val: -2 }), 3),
        Word::int(u32::MAX >> 2),
        Word::obj(Box::new(Obj { id: 3, name: "three".into(), val: 100 }), 2),
    ];
    for w in &words { println!("word {}", w.show()); }
    for w in &words { w.bump(); w.bump(); }
    words.swap(1, 4);
    for w in &words { println!("word after {}", w.show()); }
    // the same exposed address, made into a pointer twice, is the same pointer
    let a1 = words[1].0 & !MASK;
    let q1: *const Obj = ptr::with_exposed_provenance(a1);
    let q2: *const Obj = ptr::with_exposed_provenance(words[1].0 & !MASK);
    println!("same {} {}", q1 == q2, unsafe { &(*q1).name } == unsafe { &(*q2).name });
    for w in words { w.free(); }

    // exposing an element's address and coming back to a neighbour by integer arithmetic
    let mut grid = [[0u32; 4]; 3];
    let g0 = grid.as_mut_ptr().cast::<u32>();
    let a = unsafe { g0.add(5) }.expose_provenance();
    let neighbour: *mut u32 = ptr::with_exposed_provenance_mut(a + 4);
    unsafe { *neighbour = 77; *ptr::with_exposed_provenance_mut::<u32>(a - 4 * 4) = 11; }
    println!("grid {:?} {}", grid, (a - g0.addr()) / 4);

    // Rc's pointer exposed and tagged, then back to an Rc
    let rc = Rc::new(Obj { id: 42, name: "rc".into(), val: 0 });
    let raw = Rc::into_raw(rc);
    let word = raw.expose_provenance() | 3;
    let back: *const Obj = ptr::with_exposed_provenance(word & !3);
    let rc = unsafe { Rc::from_raw(back) };
    println!("rc back {} {} strong {}", rc.id, rc.name, Rc::strong_count(&rc));
    // a dangling, never-dereferenced sentinel made without provenance
    let sentinel: *const Obj = ptr::without_provenance(usize::MAX & !MASK);
    println!("sentinel {} null {} {}", sentinel.addr() & MASK, sentinel.is_null(), ptr::without_provenance::<u8>(0).is_null());
    // align_offset on a byte pointer inside an 8-aligned array
    let bytes = [0u64; 3];
    let bp = bytes.as_ptr().cast::<u8>();
    println!("align_offset {:?}", (0..9).map(|i| unsafe { bp.add(i) }.align_offset(8)).collect::<Vec<_>>());
}
