// Vectors of arrays and of arrays of options: cloned, extended and written into spare capacity.
#[derive(Clone, Copy, Debug, PartialEq)]
struct P { x: i32, y: i32 }
fn main() {
    let ps = vec![P { x: 1, y: 2 }, P { x: 3, y: 4 }];
    let mut qs = ps.clone(); qs[0].x = 10;
    let mut rs = [P { x: 0, y: 0 }; 2]; rs.copy_from_slice(&ps); rs[1].y = 40;
    let mut ws = ps.clone(); ws.copy_within(0..1, 1); ws[1].x = 99;
    println!("{:?} {:?} {:?} {:?}", ps, qs, rs, ws);
    let v: Vec<[Option<u32>; 2]> = vec![[Some(1), None], [None, Some(4)], [Some(5), Some(6)]];
    let w = v.clone();
    let mut u: Vec<[u64; 3]> = Vec::with_capacity(4);
    u.extend_from_slice(&[[1, 2, 3], [4, 5, 6]]);
    u.push([7, 8, 9]);
    let mut z = u.clone(); z[1][2] = 60;
    let mut s: Vec<[String; 2]> = Vec::new();
    s.push([String::from("a"), String::from("b")]);
    let t = s.clone();
    s[0][0].push('!');
    println!("{:?} {:?} {:?} {:?} {:?} {:?}", w, u, z, s, t, v == w);
}
