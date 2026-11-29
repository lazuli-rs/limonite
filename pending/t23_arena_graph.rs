// T23 (docs/TORTURE.md): a chunked arena handing out &'a nodes, Cell<Option<&'a Node>> cycles, RefCell<Vec<&'a Node>> edges, and pointer-keyed visited sets; one node's address is the same by every route
use std::cell::{Cell, RefCell};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::mem::size_of;
use std::ptr;

// typed_arena's shape: chunks that never reallocate, so references into them stay valid while the arena lives
struct Arena<T> { chunks: RefCell<Vec<Vec<T>>> }
impl<T> Arena<T> {
    fn new() -> Arena<T> { Arena { chunks: RefCell::new(vec![Vec::with_capacity(4)]) } }
    fn alloc(&self, t: T) -> &T {
        let mut chunks = self.chunks.borrow_mut();
        let last = chunks.last().unwrap();
        if last.len() == last.capacity() {
            let cap = last.capacity() * 2;
            chunks.push(Vec::with_capacity(cap));
        }
        let chunk = chunks.last_mut().unwrap();
        let i = chunk.len();
        chunk.push(t);
        // the chunk's buffer never moves (it is never pushed past its capacity), so this outlives the borrow
        unsafe { &*chunk.as_ptr().add(i) }
    }
    // (chunk, index) of an element, found from its address alone
    fn locate(&self, p: *const T) -> Option<(usize, usize)> {
        let chunks = self.chunks.borrow();
        for (c, ch) in chunks.iter().enumerate() {
            let base = ch.as_ptr() as usize;
            let a = p as usize;
            if a >= base && a < base + ch.len() * size_of::<T>() {
                let off = a - base;
                assert_eq!(off % size_of::<T>(), 0);
                return Some((c, off / size_of::<T>()));
            }
        }
        None
    }
    fn sizes(&self) -> Vec<(usize, usize)> { self.chunks.borrow().iter().map(|c| (c.len(), c.capacity())).collect() }
}

struct Node<'a> {
    id: u32,
    label: String,
    next: Cell<Option<&'a Node<'a>>>,
    edges: RefCell<Vec<&'a Node<'a>>>,
    mark: Cell<u32>,
    home: Cell<(usize, usize)>,
}
fn addr(n: &Node) -> usize { n as *const Node as usize }

fn dfs<'a>(start: &'a Node<'a>, seen: &mut HashSet<*const Node<'a>>, order: &mut Vec<u32>) {
    let mut stack = vec![start];
    while let Some(n) = stack.pop() {
        if !seen.insert(n as *const _) { continue; }
        order.push(n.id);
        n.mark.set(n.mark.get() + 1);
        let edges = n.edges.borrow();
        for &e in edges.iter().rev() { if !seen.contains(&(e as *const _)) { stack.push(e); } }
        if let Some(nx) = n.next.get() { if !seen.contains(&(nx as *const _)) { stack.push(nx); } }
    }
}

// Floyd's cycle finding over `next`, comparing node identities
fn cycle<'a>(start: &'a Node<'a>) -> Option<(usize, usize)> {
    let step = |n: &'a Node<'a>| n.next.get();
    let (mut slow, mut fast) = (start, start);
    loop {
        slow = step(slow)?;
        fast = step(step(fast)?)?;
        if ptr::eq(slow, fast) { break; }
    }
    let mut mu = 0;
    let mut a = start;
    while !ptr::eq(a, slow) { a = step(a)?; slow = step(slow)?; mu += 1; }
    let mut lam = 1;
    let mut b = step(a)?;
    while !ptr::eq(a, b) { b = step(b)?; lam += 1; }
    Some((mu, lam))
}

fn main() {
    let arena: Arena<Node> = Arena::new();
    let mut nodes: Vec<&Node> = Vec::new();
    let mut seed = 0x2545_f491u32;
    for i in 0..23u32 {
        let n = arena.alloc(Node { id: i, label: format!("n{i}"), next: Cell::new(None), edges: RefCell::new(Vec::new()), mark: Cell::new(0), home: Cell::new((0, 0)) });
        nodes.push(n);
    }
    println!("chunks {:?}", arena.sizes());
    // where each node lives, from its address
    let mut bad = 0;
    for n in &nodes {
        let home = arena.locate(*n).unwrap();
        n.home.set(home);
        print!("{}@{:?} ", n.id, home);
    }
    println!();
    // a ring through `next` with a tail: 0 -> 1 -> .. -> 4 -> 5 -> .. -> 22 -> 5
    for w in nodes.windows(2) { w[0].next.set(Some(w[1])); }
    nodes[22].next.set(Some(nodes[5]));
    // pseudo-random edges, some back to self, some duplicates
    for n in &nodes {
        for _ in 0..(n.id % 3 + 1) {
            seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5;
            n.edges.borrow_mut().push(nodes[(seed % 23) as usize]);
        }
    }
    for n in nodes.iter().take(6) {
        println!("node {} next {:?} edges {:?}", n.label, n.next.get().map(|m| m.id), n.edges.borrow().iter().map(|e| e.id).collect::<Vec<_>>());
    }
    println!("cycle from 0 {:?} from 9 {:?}", cycle(nodes[0]), cycle(nodes[9]));

    // the same node by every route has the same address: the arena's return, a chunk element, `next`, an edge
    {
        let chunks = arena.chunks.borrow();
        for n in &nodes {
            let (c, i) = n.home.get();
            let via_chunk = addr(&chunks[c][i]);
            let via_iter = chunks[c].iter().nth(i).map(addr).unwrap();
            let via_ptr = unsafe { chunks[c].as_ptr().add(i) } as usize;
            if via_chunk != addr(n) || via_iter != addr(n) || via_ptr != addr(n) { bad += 1; println!("node {} differs by chunk", n.id); }
        }
    }
    for n in &nodes {
        if let Some(m) = n.next.get() { if addr(m) != addr(nodes[m.id as usize]) { bad += 1; println!("next of {} differs", n.id); } }
        for e in n.edges.borrow().iter() {
            if addr(*e) != addr(nodes[e.id as usize]) || !ptr::eq(*e, nodes[e.id as usize]) { bad += 1; println!("edge {} -> {} differs", n.id, e.id); }
            if arena.locate(*e) != Some(e.home.get()) { bad += 1; println!("edge {} -> {} is elsewhere", n.id, e.id); }
        }
    }
    println!("routes disagree {bad}");

    // within one chunk, addresses order as indices, a fixed stride apart
    let chunks = arena.sizes();
    for c in 0..chunks.len() {
        let mut by_addr: BTreeMap<usize, u32> = BTreeMap::new();
        for n in nodes.iter().filter(|n| n.home.get().0 == c) { by_addr.insert(addr(n), n.id); }
        let base = *by_addr.keys().next().unwrap();
        let strides: Vec<usize> = by_addr.keys().map(|a| (a - base) / size_of::<Node>()).collect();
        println!("chunk {c} by address {:?} slots {:?}", by_addr.values().collect::<Vec<_>>(), strides);
    }

    // DFS from several roots with pointer-keyed visited sets
    let mut seen: HashSet<*const Node> = HashSet::new();
    let mut order = Vec::new();
    dfs(nodes[0], &mut seen, &mut order);
    println!("dfs 0: {} seen {:?}", seen.len(), order);
    let mut seen2 = HashSet::new();
    let mut order2 = Vec::new();
    dfs(nodes[17], &mut seen2, &mut order2);
    println!("dfs 17: {} seen {:?}", seen2.len(), order2);
    let both = seen.intersection(&seen2).count();
    println!("both {both} marks {:?}", nodes.iter().map(|n| n.mark.get()).collect::<Vec<_>>());

    // an address-keyed map of in-degrees, read back in node order
    let mut indeg: HashMap<usize, u32> = HashMap::new();
    for n in &nodes {
        for e in n.edges.borrow().iter() { *indeg.entry(addr(*e)).or_default() += 1; }
        if let Some(m) = n.next.get() { *indeg.entry(addr(m)).or_default() += 1; }
    }
    println!("indegree {:?}", nodes.iter().map(|n| indeg.get(&addr(n)).copied().unwrap_or(0)).collect::<Vec<_>>());
    // rewire: reverse the ring by swapping through the Cells, then re-check the cycle
    let ring: Vec<&Node> = (5..23).map(|i| nodes[i]).collect();
    for (i, n) in ring.iter().enumerate() { n.next.set(Some(ring[(i + ring.len() - 1) % ring.len()])); }
    nodes[4].next.set(Some(nodes[22]));
    let mut walk = Vec::new();
    let mut cur = Some(nodes[0]);
    for _ in 0..30 { let Some(n) = cur else { break }; walk.push(n.id); cur = n.next.get(); }
    println!("reversed ring walk {:?} cycle {:?}", walk, cycle(nodes[0]));
    // a cycle of two through Cells swapped with Cell::swap
    nodes[1].next.swap(&nodes[2].next);
    println!("after swap: 1 -> {:?}, 2 -> {:?}, cycle {:?}", nodes[1].next.get().map(|n| n.id), nodes[2].next.get().map(|n| n.id), cycle(nodes[0]));
    let labels: Vec<&str> = nodes.iter().filter(|n| n.mark.get() > 1).map(|n| n.label.as_str()).collect();
    println!("visited twice {:?}", labels);
}
