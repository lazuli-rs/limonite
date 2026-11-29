// Box::clone of a String, a Vec and a struct holding them: std's Box::clone allocates an uninitialized box
// (Box::new_uninit) and writes the clone through it, which needs a blank of the type to write into (consts.rs `blank`).
#[derive(Clone, Debug)]
struct Named { name: String, tags: Vec<String>, n: u32 }
fn main() {
    let a = Box::new(String::from("hi"));
    let mut b = a.clone();
    b.push('!');
    println!("{a} {b}");
    let v = Box::new(vec![1u32, 2, 3]);
    let mut w = v.clone();
    w.push(4);
    println!("{v:?} {w:?}");
    let s = Box::new(vec![String::from("x"), String::from("y")]);
    let mut t = s.clone();
    t[0].push('z');
    println!("{s:?} {t:?}");
    let n = Box::new(Named { name: "n".into(), tags: vec!["t".into()], n: 7 });
    let mut m = n.clone();
    m.name.push('2'); m.tags.clear(); m.n += 1;
    println!("{n:?} {m:?}");
    let nested: Vec<Box<String>> = vec![Box::new("p".into()), Box::new("q".into())];
    let mut c = nested.clone();
    c[1].push('!');
    println!("{nested:?} {c:?} {}", Box::new(5u32).clone());
    let bb = Box::new(Box::new(String::from("deep")));
    println!("{}", bb.clone());
}
