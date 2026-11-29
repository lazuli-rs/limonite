// T06 (docs/TORTURE.md): `[[f32; 3]; 4]` through as_flattened(_mut), as_chunks/as_rchunks(_mut), row references, row swaps, pointer casts and transmute to and from `[f32; 12]`; also nested `[[[u16; 2]; 2]; 2]`, empty dimensions, arrays of rows in a struct and in a Vec
use std::mem;

#[derive(Debug, Clone, Copy)]
struct Mesh {
    id: u8,
    m: [[f32; 3]; 4],
    w: [[u8; 2]; 3],
}

fn show(label: &str, m: &[[f32; 3]; 4]) {
    println!("{label}: {:?}", m);
}

#[inline(never)]
fn row_sum(r: &[f32; 3]) -> f32 {
    r[0] + r[1] + r[2]
}

#[inline(never)]
fn scale_row(r: &mut [f32; 3], k: f32) {
    for x in r.iter_mut() {
        *x *= k;
    }
}

#[inline(never)]
fn flat_mut(m: &mut [[f32; 3]]) -> &mut [f32] {
    m.as_flattened_mut()
}

fn build() -> [[f32; 3]; 4] {
    let mut m = [[0f32; 3]; 4];
    for (i, row) in m.iter_mut().enumerate() {
        for (j, x) in row.iter_mut().enumerate() {
            *x = (i * 3 + j) as f32 + 0.1 * j as f32;
        }
    }
    m
}

fn flattened() {
    println!("-- as_flattened");
    let mut m = build();
    show("built", &m);
    let f = m.as_flattened();
    println!("len {} f[0] {} f[4] {} f[11] {}", f.len(), f[0], f[4], f[11]);
    println!("sum {}", f.iter().sum::<f32>());
    let f = m.as_flattened_mut();
    f[7] = -7.5;
    f[0] += 0.25;
    f.swap(1, 10);
    println!("m[2][1] {} m[0] {:?} m[3] {:?}", m[2][1], m[0], m[3]);
    let f = flat_mut(&mut m[1..3]);
    f.reverse();
    show("middle rows reversed", &m);
    let f = m.as_flattened_mut();
    f.sort_by(|a, b| a.total_cmp(b));
    show("flat sort", &m);
    let w: Vec<f32> = m.as_flattened().windows(3).map(|w| w[0] - w[2]).collect();
    println!("windows {:?}", w);
    let c: Vec<f32> = m.as_flattened().chunks_exact(5).map(|c| c.iter().product()).collect();
    println!("chunks_exact(5) {:?} rem {:?}", c, m.as_flattened().chunks_exact(5).remainder());
}

fn chunks() {
    println!("-- as_chunks");
    let mut m = build();
    let flat = m.as_flattened();
    let (rows, rem) = flat.as_chunks::<3>();
    println!("<3> {} rows, rem {:?}, rows[2] {:?}", rows.len(), rem, rows[2]);
    let (c4, rem) = flat.as_chunks::<4>();
    println!("<4> {:?} rem {:?}", c4, rem);
    let (c5, rem) = flat.as_chunks::<5>();
    println!("<5> {:?} rem {:?}", c5, rem);
    let (rem, c5) = flat.as_rchunks::<5>();
    println!("r<5> rem {:?} {:?}", rem, c5);
    let (c12, rem) = flat.as_chunks::<12>();
    println!("<12> {} {:?}", c12.len(), rem.len());
    let (c13, rem) = flat.as_chunks::<13>();
    println!("<13> {} {}", c13.len(), rem.len());
    let (c1, _) = flat.as_chunks::<1>();
    println!("<1> {:?}", &c1[9..]);
    // regroup the same storage as [[f32; 2]; 6] and write through it
    let flat = m.as_flattened_mut();
    let (pairs, rem) = flat.as_chunks_mut::<2>();
    assert!(rem.is_empty());
    for (k, p) in pairs.iter_mut().enumerate() {
        p.swap(0, 1);
        p[0] += k as f32 * 100.0;
    }
    show("pairs swapped", &m);
    let flat = m.as_flattened_mut();
    let (quads, rem) = flat.as_chunks_mut::<4>();
    quads[1] = [1.0, 2.0, 3.0, 4.0];
    println!("rem {}", rem.len());
    let (rem, tri) = m.as_flattened_mut().as_rchunks_mut::<5>();
    rem[0] = 0.5;
    tri[1][4] = 99.0;
    show("rchunks", &m);
    // a flattened slice back to rows with as_chunks
    let rows: &[[f32; 3]] = m.as_flattened().as_chunks::<3>().0;
    println!("rows {:?} equal {}", rows.len(), rows == &m[..]);
}

fn rows() {
    println!("-- row refs");
    let mut m = build();
    let r1: &[f32; 3] = &m[1];
    let r3 = &m[3];
    println!("row sums {} {} {:?}", row_sum(r1), row_sum(r3), m.iter().map(row_sum).collect::<Vec<_>>());
    let r = &mut m[2];
    r[0] = 100.0;
    scale_row(r, 0.5);
    scale_row(&mut m[0], -2.0);
    show("scaled", &m);
    m.swap(0, 3);
    m[0][1] = 1.5;
    show("swap 0,3", &m);
    let (top, bottom) = m.split_at_mut(2);
    mem::swap(&mut top[1], &mut bottom[0]);
    top[1][2] = -1.0;
    bottom[0][0] = -2.0;
    show("mem::swap rows", &m);
    let saved = m[1];
    m[1] = [9.0; 3];
    m[2] = saved;
    m[2][0] += 0.125;
    println!("saved {:?}", saved);
    show("copied rows", &m);
    let col: Vec<f32> = m.iter().map(|r| r[1]).collect();
    println!("column 1 {:?}", col);
    let tail: &[f32] = &m[3][1..];
    println!("tail {:?}", tail);
    m.reverse();
    m.rotate_left(1);
    show("reverse+rotate", &m);
    for row in m.iter_mut() {
        row.reverse();
    }
    show("rows reversed", &m);
    let refs: Vec<&mut [f32; 3]> = m.iter_mut().filter(|r| r[0] > 0.0).collect();
    let n = refs.len();
    for r in refs {
        r[1] = 0.0;
    }
    println!("{n} rows touched");
    show("filtered", &m);
}

fn transmutes() {
    println!("-- transmute and casts");
    let m = build();
    let f: [f32; 12] = unsafe { mem::transmute(m) };
    println!("flat {:?}", f);
    let mut back: [[f32; 3]; 4] = unsafe { mem::transmute(f) };
    back[1][1] = 0.0;
    show("back", &back);
    let r: &[f32; 12] = unsafe { &*(&back as *const [[f32; 3]; 4] as *const [f32; 12]) };
    println!("via ref r[4] {} r[5] {}", r[4], r[5]);
    let p = back.as_mut_ptr().cast::<f32>();
    unsafe {
        *p.add(5) = 55.0;
        p.add(11).write(p.add(0).read() + 1000.0);
    }
    show("via ptr", &back);
    let r2: &mut [[f32; 6]; 2] = unsafe { &mut *(&mut back as *mut [[f32; 3]; 4] as *mut [[f32; 6]; 2]) };
    r2[1][0] = -3.0;
    r2.swap(0, 1);
    show("as [[f32; 6]; 2]", &back);
    let s = unsafe { std::slice::from_raw_parts(back.as_ptr().cast::<f32>().add(2), 7) };
    println!("from_raw_parts {:?}", s);
    let bits: [u32; 12] = unsafe { mem::transmute(back) };
    println!("bits {:08x?}", &bits[..4]);
    let t: [[f32; 4]; 3] = unsafe { mem::transmute(back) };
    println!("as [[f32; 4]; 3] {:?}", t);
    println!("sizes {} {} {}", mem::size_of::<[[f32; 3]; 4]>(), mem::size_of::<[[f32; 0]; 4]>(), mem::size_of::<[[f32; 3]; 0]>());
}

fn nested_and_empty() {
    println!("-- nested and empty");
    let mut c = [[[0u16; 2]; 2]; 2];
    for (i, x) in c.as_flattened_mut().as_flattened_mut().iter_mut().enumerate() {
        *x = (i as u16 + 1) * 1111;
    }
    println!("{:?}", c);
    c[1][0][1] = 7;
    let flat = c.as_flattened().as_flattened();
    println!("flat {:?}", flat);
    let mid: &[[u16; 2]] = c.as_flattened();
    println!("mid {:?}", mid);
    let mut c2: [u16; 8] = unsafe { mem::transmute(c) };
    c2.rotate_right(3);
    let c3: [[[u16; 2]; 2]; 2] = unsafe { mem::transmute(c2) };
    println!("rotated {:?}", c3);
    let e1: [[f32; 0]; 4] = [[]; 4];
    let e2: [[f32; 3]; 0] = [];
    println!("empty {} {} {:?} {:?}", e1.as_flattened().len(), e2.as_flattened().len(), e1, e2);
    let (ch, rem) = e2.as_flattened().as_chunks::<3>();
    println!("empty chunks {} {}", ch.len(), rem.len());
    let mut bools = [[false; 3]; 2];
    bools.as_flattened_mut()[4] = true;
    bools[0][0] = true;
    println!("bools {:?} {:?}", bools, bools.as_flattened().iter().filter(|b| **b).count());
    let mut chars = [['a'; 2]; 2];
    chars.as_flattened_mut().copy_from_slice(&['w', 'x', 'y', 'é']);
    println!("chars {:?}", chars);
    let mut wides = [[0u64; 2]; 2];
    wides.as_flattened_mut()[3] = u64::MAX;
    wides[0][1] = 1 << 63;
    println!("u64 {:?}", wides.as_flattened());
}

fn in_structs() {
    println!("-- in a struct and a Vec");
    let mut mesh = Mesh { id: 1, m: build(), w: [[1, 2], [3, 4], [5, 6]] };
    mesh.m.as_flattened_mut()[6] = 0.0;
    mesh.w.as_flattened_mut().reverse();
    let copy = mesh;
    mesh.m[0][0] = -1.0;
    mesh.w[0][0] = 0;
    println!("{:?}", mesh);
    println!("{:?}", copy);
    let mut v: Vec<[f32; 3]> = mesh.m.to_vec();
    v.push([1.0, 2.0, 3.0]);
    v.as_flattened_mut()[14] = 33.0;
    v.swap(0, 4);
    println!("vec {:?}", v);
    let flat: Vec<f32> = v.as_flattened().to_vec();
    let (back, rem) = flat.as_chunks::<3>();
    println!("roundtrip {} rem {}", back == &v[..], rem.len());
    let mut meshes = vec![mesh, copy];
    meshes[1].m[3] = [7.0; 3];
    meshes.swap(0, 1);
    let all: f32 = meshes.iter().map(|m| m.m.as_flattened().iter().sum::<f32>()).sum();
    println!("ids {} {} total {}", meshes[0].id, meshes[1].id, all);
}

fn main() {
    flattened();
    chunks();
    rows();
    transmutes();
    nested_and_empty();
    in_structs();
}
