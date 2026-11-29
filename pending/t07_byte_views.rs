// T07 (docs/TORTURE.md): `[u32]` read and written as `[u8]` and back, `[u16]`/`[i8]`/`[f32]`/`[[u8; 4]]` views of the same words, unaligned reads and writes at every offset, align_to(_mut) on aligned buffers, and a hand-written word-at-a-time memchr checked against a naive one
use std::mem;
use std::ptr;
use std::slice;

#[repr(C, align(8))]
struct Aligned<const N: usize>([u8; N]);

fn bytes_of(w: &[u32]) -> &[u8] {
    unsafe { slice::from_raw_parts(w.as_ptr() as *const u8, mem::size_of_val(w)) }
}
fn bytes_of_mut(w: &mut [u32]) -> &mut [u8] {
    unsafe { slice::from_raw_parts_mut(w.as_mut_ptr() as *mut u8, mem::size_of_val(w)) }
}

fn words_as_bytes() {
    println!("-- [u32] as [u8]");
    let mut w = [0x0403_0201u32, 0xdead_beef, 0, u32::MAX, 0x8000_0001];
    println!("bytes {:02x?}", bytes_of(&w));
    {
        let b = bytes_of_mut(&mut w);
        b[0] = 0xff;
        b[5] = 0x00;
        b[8..12].copy_from_slice(&[1, 2, 3, 4]);
        b[19] = 0x7f;
        b.swap(12, 16);
    }
    println!("words {:08x?}", w);
    let b = bytes_of_mut(&mut w);
    b.reverse();
    println!("reversed bytes as words {:08x?}", w);
    let b = bytes_of_mut(&mut w);
    b.rotate_left(1);
    for x in b.iter_mut().step_by(4) {
        *x ^= 0xaa;
    }
    println!("rotated {:08x?}", w);
    // the same words as u16, i8, f32 and [u8; 4]
    let mut w = [0x3f80_0000u32, 0xc120_0000, 0x7f80_0000, 0x0000_0001];
    let h: &[u16] = unsafe { slice::from_raw_parts(w.as_ptr() as *const u16, 8) };
    println!("u16 {:04x?}", h);
    let i: &[i8] = unsafe { slice::from_raw_parts(w.as_ptr() as *const i8, 16) };
    println!("i8 {:?}", i);
    let f: &[f32] = unsafe { slice::from_raw_parts(w.as_ptr() as *const f32, 4) };
    println!("f32 {:?} {:e}", f, f[3]);
    let q: &mut [[u8; 4]] = unsafe { slice::from_raw_parts_mut(w.as_mut_ptr() as *mut [u8; 4], 4) };
    q[1].reverse();
    q.swap(0, 3);
    println!("after [u8; 4] edits {:08x?}", w);
    let h: &mut [u16] = unsafe { slice::from_raw_parts_mut(w.as_mut_ptr() as *mut u16, 8) };
    h[1] = 0xbeef;
    h[6] = h[6].wrapping_add(1);
    println!("after u16 edits {:08x?}", w);
    // and a Vec<u32> on the heap
    let mut v: Vec<u32> = (0..6).map(|i| 0x1111_1111 * i).collect();
    let b = bytes_of_mut(&mut v);
    b[3] = 0;
    b[22] = 0xcc;
    let sum: u32 = b.iter().map(|&x| x as u32).sum();
    println!("vec {:08x?} byte sum {sum}", v);
    let chars = ['a', 'é', '€', '😀'];
    let cb: &[u8] = unsafe { slice::from_raw_parts(chars.as_ptr() as *const u8, 16) };
    println!("chars as bytes {:02x?}", cb);
    let cw: &[u32] = unsafe { slice::from_raw_parts(chars.as_ptr() as *const u32, 4) };
    println!("chars as u32 {:x?}", cw);
}

fn bytes_as_words() {
    println!("-- [u8] as [u32]");
    let mut buf = Aligned([0u8; 24]);
    for (i, b) in buf.0.iter_mut().enumerate() {
        *b = (i * 17) as u8;
    }
    let w: &[u32] = unsafe { slice::from_raw_parts(buf.0.as_ptr() as *const u32, 6) };
    println!("u32 {:08x?}", w);
    let d: &[u64] = unsafe { slice::from_raw_parts(buf.0.as_ptr() as *const u64, 3) };
    println!("u64 {:016x?}", d);
    let wm: &mut [u32] = unsafe { slice::from_raw_parts_mut(buf.0.as_mut_ptr() as *mut u32, 6) };
    wm[1] = 0xa1b2_c3d4;
    wm[5] = !wm[5];
    wm.swap(0, 2);
    println!("bytes {:02x?}", buf.0);
    let dm: &mut [u64] = unsafe { slice::from_raw_parts_mut(buf.0.as_mut_ptr() as *mut u64, 3) };
    dm[2] = u64::MAX - 0xff;
    dm[0] = dm[0].rotate_left(8);
    println!("bytes {:02x?}", buf.0);
}

fn unaligned() {
    println!("-- unaligned");
    let mut b = [0u8; 20];
    for (i, x) in b.iter_mut().enumerate() {
        *x = 0x10 + i as u8;
    }
    let p = b.as_ptr();
    for off in 0..=4 {
        let x32 = unsafe { ptr::read_unaligned(p.add(off) as *const u32) };
        let x16 = unsafe { ptr::read_unaligned(p.add(off) as *const u16) };
        let x64 = unsafe { ptr::read_unaligned(p.add(off) as *const u64) };
        let f = unsafe { ptr::read_unaligned(p.add(off) as *const f32) };
        let by: [u8; 4] = b[off..off + 4].try_into().unwrap();
        println!("off {off}: u16 {x16:04x} u32 {x32:08x} u64 {x64:016x} f32 {f:e} le {:08x} be {:08x}", u32::from_le_bytes(by), u32::from_be_bytes(by));
    }
    let q = b.as_mut_ptr();
    unsafe {
        ptr::write_unaligned(q.add(1) as *mut u32, 0xaabb_ccdd);
        ptr::write_unaligned(q.add(7) as *mut u64, 0x0102_0304_0506_0708);
        ptr::write_unaligned(q.add(15) as *mut u16, 0xfffe);
        ptr::write_unaligned(q.add(16) as *mut f32, -0.0);
    }
    println!("after writes {:02x?}", b);
    // a packed struct forces unaligned fields
    #[repr(C, packed)]
    #[derive(Clone, Copy)]
    struct Packed {
        a: u8,
        b: u32,
        c: u16,
        d: u64,
    }
    let mut pk = Packed { a: 1, b: 0x0203_0405, c: 0x0607, d: 0x0809_0a0b_0c0d_0e0f };
    let raw: [u8; 15] = unsafe { mem::transmute(pk) };
    println!("packed {:02x?}", raw);
    pk.b = pk.b.swap_bytes();
    pk.d = { pk.d } >> 4;
    let pb = ptr::addr_of_mut!(pk.c);
    unsafe { pb.write_unaligned(pb.read_unaligned() + 1) };
    let (b2, c2, d2) = (pk.b, pk.c, pk.d);
    println!("packed fields {:x} {:x} {:x}", b2, c2, d2);
    let raw: [u8; 15] = unsafe { mem::transmute(pk) };
    println!("packed {:02x?}", raw);
}

fn align_to() {
    println!("-- align_to");
    let mut buf = Aligned([0u8; 27]);
    for (i, b) in buf.0.iter_mut().enumerate() {
        *b = i as u8 * 3;
    }
    for start in 0..5 {
        let (pre, mid, post) = unsafe { buf.0[start..].align_to::<u32>() };
        println!("u32 from {start}: {} {:08x?} {}", pre.len(), mid, post.len());
    }
    for start in [0usize, 1, 7, 8, 9] {
        let (pre, mid, post) = unsafe { buf.0[start..].align_to::<u64>() };
        println!("u64 from {start}: {:?} {:016x?} {:?}", pre, mid, post);
    }
    let (pre, mid, post) = unsafe { buf.0[2..].align_to::<u16>() };
    println!("u16 from 2: {} {} {}", pre.len(), mid.len(), post.len());
    let (pre, mid, post) = unsafe { buf.0[..3].align_to::<u32>() };
    println!("short: {} {} {}", pre.len(), mid.len(), post.len());
    {
        let (pre, mid, post) = unsafe { buf.0[1..].align_to_mut::<u32>() };
        for b in pre.iter_mut() {
            *b = 0xee;
        }
        for w in mid.iter_mut() {
            *w = w.swap_bytes() ^ 0x0101_0101;
        }
        for b in post.iter_mut() {
            *b = 0xdd;
        }
    }
    println!("after align_to_mut {:02x?}", buf.0);
    // words seen as smaller units: always aligned
    let ws = [0x1122_3344u32, 0x5566_7788];
    let (p, m, s) = unsafe { ws.align_to::<u16>() };
    println!("u32 -> u16 {} {:04x?} {}", p.len(), m, s.len());
    let (p, m, s) = unsafe { ws.align_to::<[u8; 2]>() };
    println!("u32 -> [u8; 2] {} {:02x?} {}", p.len(), m, s.len());
    let fl = [1.0f32, -2.5, 1e-40];
    let (p, m, s) = unsafe { fl.align_to::<u32>() };
    println!("f32 -> u32 {} {:08x?} {}", p.len(), m, s.len());
}

const LO: usize = usize::MAX / 255;
const HI: usize = LO << 7;

fn has_zero(x: usize) -> bool {
    x.wrapping_sub(LO) & !x & HI != 0
}

#[inline(never)]
fn memchr(needle: u8, hay: &[u8]) -> Option<usize> {
    let n = hay.len();
    let p = hay.as_ptr();
    let w = mem::size_of::<usize>();
    let mut i = 0;
    let head = p.align_offset(w).min(n);
    while i < head {
        if hay[i] == needle {
            return Some(i);
        }
        i += 1;
    }
    let rep = LO * needle as usize;
    while i + w <= n {
        let word = unsafe { *(p.add(i) as *const usize) };
        if has_zero(word ^ rep) {
            break;
        }
        i += w;
    }
    while i < n {
        if hay[i] == needle {
            return Some(i);
        }
        i += 1;
    }
    None
}

#[inline(never)]
fn memrchr(needle: u8, hay: &[u8]) -> Option<usize> {
    let (pre, mid, post) = unsafe { hay.align_to::<usize>() };
    if let Some(i) = post.iter().rposition(|&b| b == needle) {
        return Some(pre.len() + mid.len() * mem::size_of::<usize>() + i);
    }
    let rep = LO * needle as usize;
    for (k, &word) in mid.iter().enumerate().rev() {
        if has_zero(word ^ rep) {
            let bytes = word.to_ne_bytes();
            let j = bytes.iter().rposition(|&b| b == needle).unwrap();
            return Some(pre.len() + k * mem::size_of::<usize>() + j);
        }
    }
    pre.iter().rposition(|&b| b == needle)
}

fn memchr_tests() {
    println!("-- memchr");
    let mut buf = Aligned([0u8; 40]);
    for (i, b) in buf.0.iter_mut().enumerate() {
        *b = b'a' + (i % 26) as u8;
    }
    let mut mismatches = 0;
    let mut found = Vec::new();
    for start in 0..6 {
        for end in [start, start + 1, 17, 33, 40] {
            if end < start {
                continue;
            }
            let hay = &buf.0[start..end];
            for needle in [b'a', b'c', b'h', b'n', b'z', b'0'] {
                let naive = hay.iter().position(|&b| b == needle);
                let fast = memchr(needle, hay);
                let rnaive = hay.iter().rposition(|&b| b == needle);
                let rfast = memrchr(needle, hay);
                if naive != fast || rnaive != rfast {
                    mismatches += 1;
                }
                if start == 3 && end == 33 {
                    found.push((needle as char, fast, rfast));
                }
            }
        }
    }
    println!("mismatches {mismatches}");
    println!("found {:?}", found);
    // needle at every position, with high bytes around it
    let mut hits = Vec::new();
    for pos in 0..20 {
        let mut b = Aligned([0x80u8; 24]);
        b.0[pos] = 0x00;
        b.0[pos + 3] = 0x00;
        hits.push((memchr(0, &b.0[1..]), memrchr(0, &b.0[1..])));
    }
    println!("{:?}", hits);
    let text = "the quick brown fox jumps over the lazy dog, then naps";
    let t = text.as_bytes();
    let mut pos = 0;
    let mut spaces = Vec::new();
    while let Some(k) = memchr(b' ', &t[pos..]) {
        spaces.push(pos + k);
        pos += k + 1;
    }
    println!("spaces {:?} last comma {:?}", spaces, memrchr(b',', t));
}

fn main() {
    words_as_bytes();
    bytes_as_words();
    unaligned();
    align_to();
    memchr_tests();
}
