// Swapping and shifting Arc pointers in a Vec (ropey's tree builder): the pointers move, the nodes are not copied.
use std::sync::Arc;
#[derive(Clone, Debug)]
struct Node { n: u32, kids: Vec<Arc<Node>> }
fn main() {
    let a = Arc::new(Node { n: 1, kids: vec![] });
    let b = Arc::new(Node { n: 2, kids: vec![] });
    let mut stack = vec![a.clone(), b.clone()];
    let mut left = Arc::new(Node { n: 3, kids: vec![] });
    std::mem::swap(&mut left, &mut stack[1]);
    println!("{} {} {} same {}", left.n, stack[1].n, Arc::strong_count(&b), Arc::ptr_eq(&left, &b));
    stack.insert(0, Arc::new(Node { n: 4, kids: vec![left.clone()] }));
    println!("{:?}", stack.iter().map(|x| x.n).collect::<Vec<_>>());
    let m = Arc::make_mut(&mut stack[0]);
    m.kids.push(a.clone());
    println!("{} {} {}", stack[0].kids.len(), Arc::strong_count(&a), Arc::strong_count(&stack[1]));
    let mut x = stack.pop().unwrap();
    let mut y = stack.remove(0);
    std::mem::swap(&mut x, &mut y);
    println!("{} {} {}", x.n, y.n, stack.len());
}
