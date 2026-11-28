// Numbers read from and written to byte buffers, small arrays of numbers kept in locals, and a long unrolled
// function (split into parts for V8). The checksums must match native.
fn reads(buf: &[u8]) -> u64 {
    let mut h = 0u64;
    for i in 0..buf.len() - 8 {
        let a = u16::from_le_bytes(buf[i..i + 2].try_into().unwrap()) as u64;
        let b = u32::from_be_bytes(buf[i..i + 4].try_into().unwrap()) as u64;
        let c = u64::from_be_bytes(buf[i..i + 8].try_into().unwrap());
        let d = i64::from_le_bytes(buf[i..i + 8].try_into().unwrap()) as u64;
        let e = i16::from_be_bytes(buf[i..i + 2].try_into().unwrap()) as i64 as u64;
        let f = f32::from_le_bytes(buf[i..i + 4].try_into().unwrap());
        let g = f64::from_be_bytes(buf[i..i + 8].try_into().unwrap());
        let f = if f.is_finite() { f.to_bits() as u64 } else { 1 };
        let g = if g.is_finite() { g.to_bits() } else { 2 };
        h = h.rotate_left(5) ^ a ^ b.wrapping_mul(3) ^ c ^ d.rotate_right(7) ^ e ^ f ^ g;
    }
    h
}

fn writes(n: usize) -> Vec<u8> {
    let mut out = vec![0u8; n * 31];
    let mut x = 0x9e3779b97f4a7c15u64;
    for i in 0..n {
        x ^= x << 13; x ^= x >> 7; x ^= x << 17;
        let o = i * 31;
        out[o..o + 8].copy_from_slice(&x.to_le_bytes());
        out[o + 8..o + 16].copy_from_slice(&x.to_be_bytes());
        out[o + 16..o + 20].copy_from_slice(&(x as u32).to_be_bytes());
        out[o + 20..o + 22].copy_from_slice(&(x as u16).to_le_bytes());
        out[o + 22..o + 26].copy_from_slice(&((x >> 9) as f32).to_le_bytes());
        out[o + 26..o + 30].copy_from_slice(&((x as i32) >> 3).to_le_bytes());
        out[o + 30] = x as u8;
    }
    out
}

// [u64; 2] locals: copies, element writes, and arrays that escape
#[inline(never)]
fn pairs(seed: u64, rounds: u32) -> [u64; 2] {
    let mut a = [seed, !seed];
    let mut b = [seed.rotate_left(17), seed ^ 0x5555];
    for r in 0..rounds {
        let c = a;
        a[0] = a[0].wrapping_add(b[1]).rotate_left(r % 63 + 1);
        a[1] ^= b[0].wrapping_mul(0x100000001b3);
        b = [c[1].wrapping_sub(a[0]), c[0] ^ a[1]];
        if r % 5 == 0 { std::mem::swap(&mut a, &mut b) }
    }
    let keep = [a[0] ^ b[0], a[1] ^ b[1]];
    keep
}

#[inline(never)]
fn small_i8(x: i8) -> [i8; 3] { let mut v = [x, x.wrapping_add(100), 0]; v[2] = v[0].wrapping_mul(v[1]); let w = v; [w[2], w[1], w[0]] }

macro_rules! round {
    ($a:ident, $b:ident, $c:ident, $d:ident, $k:expr) => {
        $a = $a.wrapping_add($b ^ $k).rotate_left(13) ^ ($c >> 7);
        $d = $d.wrapping_add($a).rotate_right(29) ^ $b.wrapping_mul(0x9e3779b97f4a7c15);
        $b ^= $d.wrapping_sub($c).rotate_left(5);
        $c = $c.wrapping_add($a & !$d) ^ ($b << 3);
    };
}
macro_rules! rounds8 { ($a:ident, $b:ident, $c:ident, $d:ident, $k:expr) => {
    round!($a, $b, $c, $d, $k); round!($b, $c, $d, $a, $k + 1); round!($c, $d, $a, $b, $k + 2); round!($d, $a, $b, $c, $k + 3);
    round!($a, $b, $c, $d, $k + 4); round!($b, $c, $d, $a, $k + 5); round!($c, $d, $a, $b, $k + 6); round!($d, $a, $b, $c, $k + 7);
} }
// long enough to be split, with values carried across the parts
#[inline(never)]
fn unrolled(s: &mut [u64; 4], m: &[u64; 4]) {
    let (mut a, mut b, mut c, mut d) = (s[0] ^ m[0], s[1] ^ m[1], s[2] ^ m[2], s[3] ^ m[3]);
    let mut lanes = [a, b];
    rounds8!(a, b, c, d, 1); rounds8!(a, b, c, d, 9); rounds8!(a, b, c, d, 17); rounds8!(a, b, c, d, 25);
    lanes[0] ^= a;
    rounds8!(a, b, c, d, 33); rounds8!(a, b, c, d, 41); rounds8!(a, b, c, d, 49); rounds8!(a, b, c, d, 57);
    lanes[1] = lanes[1].wrapping_add(c);
    rounds8!(a, b, c, d, 65); rounds8!(a, b, c, d, 73); rounds8!(a, b, c, d, 81); rounds8!(a, b, c, d, 89);
    rounds8!(a, b, c, d, 97); rounds8!(a, b, c, d, 105); rounds8!(a, b, c, d, 113); rounds8!(a, b, c, d, 121);
    s[0] = s[0].wrapping_add(a ^ lanes[1]);
    s[1] = s[1].wrapping_add(b);
    s[2] = s[2].wrapping_add(c ^ lanes[0]);
    s[3] = s[3].wrapping_add(d);
}

// a u128 built from u64s inside a function that mixes bits (where 64-bit values become 32-bit halves)
#[inline(never)]
fn wide(a: u64, b: u64) -> u128 {
    let x = (a ^ (a >> 7)).rotate_left(9) ^ b;
    let y = b.rotate_right(3) ^ (a << 5);
    ((y as u128) << 64) | x as u128
}
#[inline(never)]
fn wide_mix(a: u64, b: u64) -> u128 { let v = wide(a, b); (v ^ (v >> 64)) & ((b as u128) | ((a as u128) << 64)) }

fn main() {
    println!("wide {} {} {}", wide(1, 2), wide(0xdeadbeefcafef00d, 0x0123456789abcdef), wide_mix(u64::MAX, 12345));
    let w = writes(50);
    println!("writes {:x} {:?}", w.iter().fold(0u64, |h, &x| h.wrapping_mul(31).wrapping_add(x as u64)), &w[..12]);
    println!("reads {:x}", reads(&w));
    println!("pairs {:x?} {:x?}", pairs(7, 40), pairs(0xdeadbeef, 9));
    println!("small {:?} {:?}", small_i8(-3), small_i8(77));
    let mut s = [1u64, 2, 3, 4];
    for i in 0..20u64 { unrolled(&mut s, &[i, i * i, !i, i << 40]) }
    println!("unrolled {:x?}", s);
}
