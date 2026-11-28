// Arc::make_mut / Rc::make_mut on a shared value: a fresh allocation written field by field
// (UniqueArcUninit), then the value written at the data offset in bytes
use std::rc::Rc;
use std::sync::Arc;

#[derive(Clone, Debug)]
enum Node { Leaf(Vec<u32>), Inner(Vec<Arc<Node>>) }

fn main() {
    let a = Arc::new(Node::Leaf(vec![1, 2, 3]));
    let mut b = a.clone();
    if let Node::Leaf(v) = Arc::make_mut(&mut b) { v.push(4) }
    println!("{:?} {:?} {} {}", a, b, Arc::strong_count(&a), Arc::strong_count(&b));
    let mut t = Arc::new(Node::Inner(vec![a.clone(), b.clone()]));
    let t2 = t.clone();
    if let Node::Inner(v) = Arc::make_mut(&mut t) { v.pop(); }
    println!("{:?} {:?}", t, t2);
    let mut r = Rc::new(String::from("shared"));
    let r2 = r.clone();
    Rc::make_mut(&mut r).push_str(" and changed");
    println!("{} | {} | {} {}", r, r2, Rc::strong_count(&r), Rc::strong_count(&r2));
    let mut s = Arc::new([7u64; 3]);
    let s2 = s.clone();
    Arc::make_mut(&mut s)[1] = 9;
    println!("{:?} {:?}", s, s2);
}
