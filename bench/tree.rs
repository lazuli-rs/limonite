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

fn main() { let mut root = None; let mut x: u32 = 1; let mut d = 0; for _ in 0..400_000 { x = x.wrapping_mul(1664525).wrapping_add(1013904223); if !insert(&mut root, (x >> 8) as i32) { d += 1; } } let mut hits = 0; for k in 0..400_000 { if contains(&root, k * 37) { hits += 1; } } let mut sum = 0u32; walk(&root, &mut |k| sum = sum.wrapping_add(k as u32)); println!("{d} {hits} {} {sum}", depth(&root)); }
