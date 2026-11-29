// T01 (docs/TORTURE.md): a hand-written MiniVec<T> over raw alloc/realloc/dealloc for u8, u64, Point, Option<Box<T>>, (), a ZST with Drop, an in-place retype, and one raw block holding several element types
use std::alloc::{alloc, alloc_zeroed, dealloc, handle_alloc_error, realloc, Layout};
use std::fmt::Debug;
use std::mem;
use std::ptr::{self, NonNull};
use std::sync::atomic::{AtomicUsize, Ordering};

struct MiniVec<T> {
    ptr: NonNull<T>,
    cap: usize,
    len: usize,
}

impl<T> MiniVec<T> {
    fn new() -> Self {
        let cap = if mem::size_of::<T>() == 0 { usize::MAX } else { 0 };
        MiniVec { ptr: NonNull::dangling(), cap, len: 0 }
    }
    fn with_capacity(n: usize) -> Self {
        let mut v = Self::new();
        if mem::size_of::<T>() != 0 && n > 0 {
            let layout = Layout::array::<T>(n).unwrap();
            let p = unsafe { alloc(layout) };
            v.ptr = NonNull::new(p as *mut T).unwrap_or_else(|| handle_alloc_error(layout));
            v.cap = n;
        }
        v
    }
    fn set_cap(&mut self, new_cap: usize) {
        assert!(mem::size_of::<T>() != 0, "capacity overflow");
        assert!(new_cap >= self.len);
        if new_cap == self.cap {
            return;
        }
        if new_cap == 0 {
            unsafe { dealloc(self.ptr.as_ptr() as *mut u8, Layout::array::<T>(self.cap).unwrap()) };
            self.ptr = NonNull::dangling();
            self.cap = 0;
            return;
        }
        let new_layout = Layout::array::<T>(new_cap).unwrap();
        let p = if self.cap == 0 {
            unsafe { alloc(new_layout) }
        } else {
            let old = Layout::array::<T>(self.cap).unwrap();
            unsafe { realloc(self.ptr.as_ptr() as *mut u8, old, new_layout.size()) }
        };
        self.ptr = NonNull::new(p as *mut T).unwrap_or_else(|| handle_alloc_error(new_layout));
        self.cap = new_cap;
    }
    fn grow(&mut self) {
        let c = if self.cap == 0 { 1 } else { self.cap * 2 };
        self.set_cap(c);
    }
    fn push(&mut self, v: T) {
        if self.len == self.cap {
            self.grow();
        }
        unsafe { ptr::write(self.ptr.as_ptr().add(self.len), v) };
        self.len += 1;
    }
    fn pop(&mut self) -> Option<T> {
        if self.len == 0 {
            return None;
        }
        self.len -= 1;
        Some(unsafe { ptr::read(self.ptr.as_ptr().add(self.len)) })
    }
    fn insert(&mut self, i: usize, v: T) {
        assert!(i <= self.len);
        if self.len == self.cap {
            self.grow();
        }
        unsafe {
            let p = self.ptr.as_ptr().add(i);
            ptr::copy(p, p.add(1), self.len - i);
            ptr::write(p, v);
        }
        self.len += 1;
    }
    fn remove(&mut self, i: usize) -> T {
        assert!(i < self.len);
        unsafe {
            self.len -= 1;
            let p = self.ptr.as_ptr().add(i);
            let v = ptr::read(p);
            ptr::copy(p.add(1), p, self.len - i);
            v
        }
    }
    fn swap_remove(&mut self, i: usize) -> T {
        assert!(i < self.len);
        unsafe {
            self.len -= 1;
            let base = self.ptr.as_ptr();
            let v = ptr::read(base.add(i));
            if i != self.len {
                ptr::copy_nonoverlapping(base.add(self.len), base.add(i), 1);
            }
            v
        }
    }
    fn truncate(&mut self, n: usize) {
        if n >= self.len {
            return;
        }
        let tail = ptr::slice_from_raw_parts_mut(unsafe { self.ptr.as_ptr().add(n) }, self.len - n);
        self.len = n;
        unsafe { ptr::drop_in_place(tail) };
    }
    fn shrink_to_fit(&mut self) {
        if mem::size_of::<T>() != 0 {
            self.set_cap(self.len);
        }
    }
    fn as_slice(&self) -> &[T] {
        unsafe { std::slice::from_raw_parts(self.ptr.as_ptr(), self.len) }
    }
    fn as_mut_slice(&mut self) -> &mut [T] {
        unsafe { std::slice::from_raw_parts_mut(self.ptr.as_ptr(), self.len) }
    }
    // reuse the block for another element type of the same size and alignment, converting each element in place
    fn map_in_place<U>(self, mut f: impl FnMut(T) -> U) -> MiniVec<U> {
        assert_eq!(mem::size_of::<T>(), mem::size_of::<U>());
        assert_eq!(mem::align_of::<T>(), mem::align_of::<U>());
        let me = mem::ManuallyDrop::new(self);
        let (p, len, cap) = (me.ptr.as_ptr(), me.len, me.cap);
        for i in 0..len {
            unsafe {
                let t = ptr::read(p.add(i));
                ptr::write(p.add(i) as *mut U, f(t));
            }
        }
        MiniVec { ptr: NonNull::new(p as *mut U).unwrap(), cap, len }
    }
}

impl<T> Drop for MiniVec<T> {
    fn drop(&mut self) {
        unsafe { ptr::drop_in_place(ptr::slice_from_raw_parts_mut(self.ptr.as_ptr(), self.len)) };
        if self.cap != 0 && mem::size_of::<T>() != 0 {
            unsafe { dealloc(self.ptr.as_ptr() as *mut u8, Layout::array::<T>(self.cap).unwrap()) };
        }
    }
}

impl<T: Debug> Debug for MiniVec<T> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.as_slice()).finish()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Point {
    x: i32,
    y: f64,
    tag: u8,
}

#[derive(Debug)]
struct Named {
    name: String,
    weight: u64,
}
impl Drop for Named {
    fn drop(&mut self) {
        println!("  drop Named({}, {})", self.name, self.weight);
    }
}

static ZDROPS: AtomicUsize = AtomicUsize::new(0);
#[derive(Debug)]
struct Z;
impl Drop for Z {
    fn drop(&mut self) {
        ZDROPS.fetch_add(1, Ordering::Relaxed);
    }
}

fn show<T: Debug>(label: &str, v: &MiniVec<T>) {
    println!("{label}: len={} cap={} {:?}", v.len, if mem::size_of::<T>() == 0 { 0 } else { v.cap }, v);
}

fn bytes() {
    println!("-- u8");
    let mut v: MiniVec<u8> = MiniVec::new();
    for i in 0..37u32 {
        v.push((i * 7 % 256) as u8);
    }
    show("pushed", &v);
    v.insert(0, 255);
    v.insert(5, 254);
    v.insert(v.len, 253);
    println!("removed {} {} {}", v.remove(1), v.remove(v.len - 1), v.swap_remove(2));
    show("edited", &v);
    v.as_mut_slice().reverse();
    v.as_mut_slice()[3] = 0;
    let sum: u32 = v.as_slice().iter().map(|&b| b as u32).sum();
    println!("sum {sum}");
    v.truncate(9);
    v.shrink_to_fit();
    show("shrunk", &v);
    while let Some(b) = v.pop() {
        print!("{b} ");
    }
    println!();
    v.shrink_to_fit();
    show("empty", &v);
    v.push(1);
    show("regrown", &v);
}

fn words() {
    println!("-- u64");
    let mut v: MiniVec<u64> = MiniVec::with_capacity(3);
    let mut x = 0x9E37_79B9_7F4A_7C15u64;
    for _ in 0..20 {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        v.push(x);
    }
    show("xorshift", &v);
    v.insert(10, u64::MAX);
    v.insert(0, 0);
    v.as_mut_slice().sort_unstable();
    println!("min {:#x} max {:#x}", v.as_slice()[0], v.as_slice()[v.len - 1]);
    let xor = v.as_slice().iter().fold(0u64, |a, &b| a ^ b.rotate_left(5));
    println!("fold {xor:#018x}");
    for i in (0..v.len).rev().step_by(3) {
        v.remove(i);
    }
    show("thinned", &v);
}

fn points() {
    println!("-- Point");
    let mut v: MiniVec<Point> = MiniVec::new();
    for i in 0..9 {
        v.push(Point { x: i * i - 20, y: i as f64 / 4.0, tag: b'a' + i as u8 });
    }
    v.insert(4, Point { x: 1000, y: -0.5, tag: b'!' });
    {
        let s = v.as_mut_slice();
        s[0].x = -1;
        s[1].y *= 10.0;
        let last = s.len() - 1;
        s.swap(2, last);
        let r = &mut s[3];
        r.tag = b'#';
    }
    show("points", &v);
    let p = v.remove(4);
    println!("removed {p:?}");
    let q = v.swap_remove(0);
    println!("swap_removed {q:?}");
    v.as_mut_slice().sort_by(|a, b| a.x.cmp(&b.x));
    show("sorted", &v);
    let total: f64 = v.as_slice().iter().map(|p| p.y).sum();
    let tags: String = v.as_slice().iter().map(|p| p.tag as char).collect();
    println!("total {total} tags {tags}");
}

fn boxes() {
    println!("-- Option<Box<Named>>");
    let mut v: MiniVec<Option<Box<Named>>> = MiniVec::new();
    for (i, n) in ["ash", "birch", "cedar", "dogwood", "elm", "fir"].iter().enumerate() {
        v.push(if i % 3 == 1 { None } else { Some(Box::new(Named { name: n.to_string(), weight: i as u64 * 1_000_000_007 })) });
    }
    println!("size_of element {}", mem::size_of::<Option<Box<Named>>>());
    let somes = v.as_slice().iter().filter(|o| o.is_some()).count();
    println!("{} elements, {somes} Some", v.len);
    if let Some(b) = v.as_mut_slice()[0].as_mut() {
        b.name.push_str("-tree");
        b.weight += 1;
    }
    let taken = v.as_mut_slice()[2].take();
    println!("took {:?}", taken.as_ref().map(|b| &b.name));
    drop(taken);
    v.as_mut_slice()[1] = Some(Box::new(Named { name: "beech".into(), weight: 7 }));
    println!("insert at 1");
    v.insert(1, Some(Box::new(Named { name: "alder".into(), weight: 9 })));
    println!("remove 3");
    let r = v.remove(3);
    println!("removed is_some={}", r.is_some());
    drop(r);
    for (i, o) in v.as_slice().iter().enumerate() {
        match o {
            Some(b) => println!("  [{i}] {} {}", b.name, b.weight),
            None => println!("  [{i}] none"),
        }
    }
    println!("truncate 2");
    v.truncate(2);
    println!("drop vec");
    drop(v);
    println!("dropped");
}

fn zsts() {
    println!("-- ()");
    let mut v: MiniVec<()> = MiniVec::new();
    for _ in 0..1000 {
        v.push(());
    }
    v.insert(500, ());
    let _ = v.remove(0);
    let mut n = 0;
    while v.pop().is_some() {
        n += 1;
    }
    println!("popped {n}, slice len {}", v.as_slice().len());
    println!("-- Z (ZST with Drop)");
    let mut z: MiniVec<Z> = MiniVec::new();
    for _ in 0..10 {
        z.push(Z);
    }
    drop(z.pop());
    println!("after pop: {}", ZDROPS.load(Ordering::Relaxed));
    z.truncate(6);
    println!("after truncate: {}", ZDROPS.load(Ordering::Relaxed));
    println!("len {} slice {:?}", z.len, z.as_slice());
    drop(z);
    println!("after drop: {}", ZDROPS.load(Ordering::Relaxed));
}

fn retype() {
    println!("-- retype u32 -> f32 -> i32, u64 -> f64");
    let mut v: MiniVec<u32> = MiniVec::new();
    for i in 0..7u32 {
        v.push(0x3F80_0000 + i * 0x0010_0000);
    }
    show("bits", &v);
    let f = v.map_in_place(f32::from_bits);
    show("floats", &f);
    let mut g = f.map_in_place(|x| (x * 100.0) as i32 - 100);
    g.push(-7);
    g.insert(0, i32::MIN);
    show("ints", &g);
    let mut w: MiniVec<u64> = MiniVec::new();
    for e in [0u64, 1023, 1024, 1025, 2047] {
        w.push(e << 52 | 0x8_0000_0000_0000);
    }
    let d = w.map_in_place(f64::from_bits);
    show("f64", &d);
}

fn mixed_block() {
    println!("-- one block, several element types");
    unsafe {
        let layout = Layout::from_size_align(32, 8).unwrap();
        let p = alloc_zeroed(layout);
        assert!(!p.is_null());
        println!("zeroed u64 at 8: {}", (p.add(8) as *const u64).read());
        (p as *mut u32).write(0xAABB_CCDD);
        (p.add(4) as *mut u16).write(0x1122);
        p.add(6).write(0x33);
        p.add(7).write(0x44);
        (p.add(8) as *mut f64).write(-2.75);
        (p.add(16) as *mut u64).write(0x0102_0304_0506_0708);
        (p.add(24) as *mut [u8; 4]).write(*b"rust");
        (p.add(28) as *mut char).write('é');
        println!("u32 {:#x} u16 {:#x} bytes {:#x} {:#x}", (p as *const u32).read(), (p.add(4) as *const u16).read(), p.add(6).read(), p.add(7).read());
        println!("f64 {} u64 {:#x} str {:?} char {:?}", (p.add(8) as *const f64).read(), (p.add(16) as *const u64).read(), std::str::from_utf8(&*(p.add(24) as *const [u8; 4])).unwrap(), (p.add(28) as *const char).read());
        let q = realloc(p, layout, 64);
        assert!(!q.is_null());
        (q.add(32) as *mut u32).write(77);
        println!("after realloc: f64 {} u64 {:#x} u32@32 {}", (q.add(8) as *const f64).read(), (q.add(16) as *const u64).read(), (q.add(32) as *const u32).read());
        let q = realloc(q, Layout::from_size_align(64, 8).unwrap(), 12);
        println!("after shrink: u32 {:#x} f64 bits {:#x}", (q as *const u32).read(), (q.add(8) as *const u32).read());
        dealloc(q, Layout::from_size_align(12, 8).unwrap());
    }
    // a freed block reused for another type
    let mut a: MiniVec<u16> = MiniVec::with_capacity(8);
    for i in 0..8 {
        a.push(i * 1111);
    }
    show("u16", &a);
    drop(a);
    let mut b: MiniVec<[u8; 2]> = MiniVec::with_capacity(8);
    for i in 0..8u8 {
        b.push([i, !i]);
    }
    show("[u8; 2]", &b);
}

fn main() {
    bytes();
    words();
    points();
    boxes();
    zsts();
    retype();
    mixed_block();
}
