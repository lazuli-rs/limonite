// T26 (docs/TORTURE.md): in-place collect retyping one buffer again and again: Vec<Point> to Vec<[i32; 2]> to Vec<u64>, and more retypes after
#[derive(Debug, Clone, Copy, PartialEq)]
#[repr(C)]
struct Point { x: i32, y: i32 }
#[derive(Debug)]
struct Loud(u32);
impl Drop for Loud { fn drop(&mut self) { if self.0 % 4 == 0 { print!("drop {} ", self.0) } } }

fn same<T, U>(before: *const T, v: &Vec<U>) -> bool { before as usize == v.as_ptr() as usize }

fn main() {
    let pts: Vec<Point> = (0..10).map(|i| Point { x: i * 3 - 7, y: -i * i }).collect();
    let cap0 = pts.capacity();
    let p0 = pts.as_ptr();
    println!("points {:?}", &pts[..3]);

    // Point -> [i32; 2]: same size and alignment, so the buffer is reused
    let pairs: Vec<[i32; 2]> = pts.into_iter().map(|p| [p.y, p.x]).collect();
    println!("pairs {:?} len {} cap {} reused {}", pairs, pairs.len(), pairs.capacity() == cap0, same(p0, &pairs));

    // [i32; 2] -> u64 (alignment differs on wasm32, so std may or may not reuse; the values must be right either way)
    let words: Vec<u64> = pairs.into_iter().map(|[a, b]| ((a as u32 as u64) << 32) | b as u32 as u64).collect();
    println!("words {:x?}", words);
    println!("words len {} cap {}", words.len(), words.capacity());

    // u64 -> [u32; 2] -> Point, filtering on the way (in place, fewer elements)
    let p1 = words.as_ptr();
    let halves: Vec<(u32, u32)> = words.into_iter().filter(|w| w & 1 == 0).map(|w| ((w >> 32) as u32, w as u32)).collect();
    println!("halves {:?} len {}", halves, halves.len());
    let cap_h = halves.capacity();
    let back: Vec<Point> = halves.into_iter().map(|(a, b)| Point { x: b as i32, y: a as i32 }).collect();
    println!("back {:?} cap kept {}", back, back.capacity() == cap_h);
    let _ = p1;

    // retyped buffer then grown and shrunk
    let mut back = back;
    back.extend((0..20).map(|i| Point { x: i, y: i }));
    back.retain(|p| p.x % 3 != 0);
    back.sort_by_key(|p| (p.y, p.x));
    println!("grown {} {:?}", back.len(), &back[..6]);

    // a larger element into a smaller one: Point (8 bytes) -> i32 (4 bytes), the capacity doubles in place
    let cap_b = back.capacity();
    let pb = back.as_ptr();
    let xs: Vec<i32> = back.into_iter().map(|p| p.x * 100 + p.y).collect();
    println!("xs {:?}", xs);
    println!("xs cap {} reused {}", xs.capacity() == cap_b * 2, same(pb, &xs));
    let mut xs = xs;
    xs.push(-1);
    xs.dedup_by_key(|x| *x / 1000);
    println!("xs after {:?}", xs);

    // i32 -> [u8; 4] -> u32 (alignment 1 to 4 and back)
    let bytes: Vec<[u8; 4]> = xs.into_iter().map(i32::to_le_bytes).collect();
    println!("bytes {:?}", &bytes[..4]);
    let u: Vec<u32> = bytes.into_iter().map(|b| u32::from_be_bytes(b)).collect();
    println!("u {:x?}", u);

    // objects with Drop into scalars and back into objects, dropping some on the way
    let louds: Vec<Loud> = (0..12).map(Loud).collect();
    let cap_l = louds.capacity();
    let ids: Vec<u32> = louds.into_iter().filter(|l| l.0 % 3 != 1).map(|l| l.0 * 7).collect();
    println!();
    println!("ids {:?} cap kept {}", ids, ids.capacity() == cap_l);
    let louds2: Vec<Loud> = ids.into_iter().map(|i| Loud(i + 1)).collect();
    println!("louds2 {:?}", louds2.iter().map(|l| l.0).collect::<Vec<_>>());

    // Strings (12 bytes on wasm32) to their lengths (4 bytes): three slots per old element
    let strs: Vec<String> = ["a", "bé", "ççç", "", "日本語", "xyz"].iter().map(|s| s.repeat(2)).collect();
    let cap_s = strs.capacity();
    let ps = strs.as_ptr();
    let lens: Vec<usize> = strs.into_iter().map(|s| s.len() + s.chars().count() * 100).collect();
    println!("lens {:?} cap {} reused {}", lens, lens.capacity() == cap_s * 3, same(ps, &lens));
    // Box<Point> to Point would need a larger slot: not in place, but the values still
    let boxes: Vec<Box<Point>> = (0..5).map(|i| Box::new(Point { x: i, y: 10 - i })).collect();
    let unboxed: Vec<Point> = boxes.into_iter().map(|b| *b).collect();
    println!("unboxed {:?}", unboxed);
    // Option<Box<u32>> (pointer-sized) to u32: in place, the None slots too
    let opts: Vec<Option<Box<u32>>> = (0..8).map(|i| if i % 3 == 0 { None } else { Some(Box::new(i * i)) }).collect();
    let cap_o = opts.capacity();
    let flat: Vec<u32> = opts.into_iter().map(|o| o.map_or(u32::MAX, |b| *b)).collect();
    println!("flat {:?} cap kept {}", flat, flat.capacity() == cap_o);
    // a chain of adapters, then collect into the same buffer again
    let chained: Vec<[u16; 2]> = flat.into_iter().enumerate().skip(1).map(|(i, x)| [i as u16, x as u16]).take(5).collect();
    println!("chained {:?}", chained);
    let sum: u32 = chained.iter().map(|[a, b]| *a as u32 * 1000 + *b as u32).sum();
    println!("sum {}", sum);
}
