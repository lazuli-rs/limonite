// slice::from_ref of a String, a Vec and a slice: a one-element slice of the value itself
enum Patterns { Single(String), Many(Vec<String>) }
impl Patterns {
    fn all(&self) -> &[String] { match self { Patterns::Single(s) => std::slice::from_ref(s), Patterns::Many(v) => v } }
}
fn main() {
    for p in [Patterns::Single("a+b".into()), Patterns::Many(vec!["x".into(), "yz".into()])] {
        let all = p.all();
        println!("{} {:?}", all.len(), all);
    }
    let v = vec![1u8, 2, 3];
    let one = std::slice::from_ref(&v);
    println!("{:?}", one);
    let s: &[u16] = &[4, 5];
    let ss = std::slice::from_ref(&s);
    println!("{:?} {}", ss, ss[0][1]);
    let d: Box<dyn std::fmt::Debug> = Box::new(7);
    println!("{:?}", std::slice::from_ref(&d));
}
