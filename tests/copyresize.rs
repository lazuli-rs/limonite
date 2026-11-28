// resize / extend_from_slice / vec![x; n] with a Copy struct: every element is its own value
#[derive(Copy, Clone, Debug)]
struct Data { root: Option<std::num::NonZeroUsize>, k: u32 }

fn main() {
    let mut v: Vec<Data> = Vec::new();
    v.resize(3, Data { root: None, k: 1 });
    v[0].root = std::num::NonZeroUsize::new(9);
    v[2].k = 5;
    println!("{:?}", v);
    let mut w = vec![Data { root: None, k: 0 }; 3];
    w[1].k = 7;
    println!("{:?}", w);
    let base = [Data { root: None, k: 2 }; 2];
    let mut e = Vec::new();
    e.extend_from_slice(&base);
    e.extend_from_slice(&base);
    e[3].k = 8;
    println!("{:?} {:?}", e, base);
    let mut f = vec![Data { root: None, k: 3 }];
    f.resize(4, f[0]);
    f[1].k = 4;
    println!("{:?}", f);
}
