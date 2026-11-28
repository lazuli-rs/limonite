#[derive(Default)]
struct Node {
    key: i32,
    left: Option<Box<Node>>,
    right: Option<Box<Node>>,
}

fn insert(tree: &mut Option<Box<Node>>, key: i32) -> bool {
    match tree {
        None => {
            *tree = Some(Box::new(Node { key, left: None, right: None }));
            true
        }
        Some(node) if key < node.key => insert(&mut node.left, key),
        Some(node) if key > node.key => insert(&mut node.right, key),
        Some(_) => false,
    }
}

fn contains(tree: &Option<Box<Node>>, key: i32) -> bool {
    let mut cur = tree;
    while let Some(node) = cur {
        if key == node.key {
            return true;
        }
        cur = if key < node.key { &node.left } else { &node.right };
    }
    false
}

fn depth(tree: &Option<Box<Node>>) -> u32 {
    match tree {
        None => 0,
        Some(n) => 1 + depth(&n.left).max(depth(&n.right)),
    }
}

fn walk(tree: &Option<Box<Node>>, visit: &mut impl FnMut(i32)) {
    if let Some(n) = tree {
        walk(&n.left, visit);
        visit(n.key);
        walk(&n.right, visit);
    }
}

fn main() {
    let mut root = None;
    for k in [50, 30, 70, 20, 40, 60, 80, 30, 65] {
        if !insert(&mut root, k) {
            println!("duplicate {k}");
        }
    }
    println!("{} {} {}", contains(&root, 65), contains(&root, 66), depth(&root));
    let mut sum = 0;
    let mut sorted = Vec::new();
    walk(&root, &mut |k| {
        sum += k;
        sorted.push(k);
    });
    println!("{sum}");
    for k in sorted {
        println!("{k}");
    }
}
