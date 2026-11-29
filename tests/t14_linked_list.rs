// T14 (docs/TORTURE.md): a singly linked list of Option<Box<Node<T>>>: push/pop at both ends, in-place reverse, `while let Some(node) = cur.as_mut()` and `&mut Option` cursors (append, insert sorted, remove_if, split_off, nth_mut), iter/iter_mut/into_iter, iterative Drop with logged drops, and Box identity (node addresses survive reversal and relinking)
use std::fmt::Debug;

struct Node<T> {
    val: T,
    next: Option<Box<Node<T>>>,
}

struct List<T> {
    head: Option<Box<Node<T>>>,
    len: usize,
}

impl<T: Debug> List<T> {
    fn new() -> Self {
        List { head: None, len: 0 }
    }
    fn push_front(&mut self, val: T) {
        let old = self.head.take();
        self.head = Some(Box::new(Node { val, next: old }));
        self.len += 1;
    }
    fn pop_front(&mut self) -> Option<T> {
        self.head.take().map(|n| {
            let n = *n;
            self.head = n.next;
            self.len -= 1;
            n.val
        })
    }
    fn push_back(&mut self, val: T) {
        let mut cur = &mut self.head;
        while let Some(node) = cur {
            cur = &mut node.next;
        }
        *cur = Some(Box::new(Node { val, next: None }));
        self.len += 1;
    }
    fn pop_back(&mut self) -> Option<T> {
        let mut cur = &mut self.head;
        loop {
            match cur {
                None => return None,
                Some(node) if node.next.is_none() => {
                    let n = cur.take().unwrap();
                    self.len -= 1;
                    return Some(n.val);
                }
                Some(node) => cur = &mut node.next,
            }
        }
    }
    fn reverse(&mut self) {
        let mut prev: Option<Box<Node<T>>> = None;
        let mut cur = self.head.take();
        while let Some(mut node) = cur {
            cur = node.next.take();
            node.next = prev;
            prev = Some(node);
        }
        self.head = prev;
    }
    fn peek(&self) -> Option<&T> {
        self.head.as_ref().map(|n| &n.val)
    }
    fn peek_mut(&mut self) -> Option<&mut T> {
        self.head.as_mut().map(|n| &mut n.val)
    }
    fn nth_mut(&mut self, k: usize) -> Option<&mut T> {
        let mut cur = self.head.as_mut();
        let mut i = 0;
        while let Some(node) = cur {
            if i == k {
                return Some(&mut node.val);
            }
            i += 1;
            cur = node.next.as_mut();
        }
        None
    }
    fn for_each_mut(&mut self, mut f: impl FnMut(usize, &mut T)) {
        // the cursor from the row: `while let Some(node) = cur.as_mut()`
        let mut cur = &mut self.head;
        let mut i = 0;
        while let Some(node) = cur.as_mut() {
            f(i, &mut node.val);
            i += 1;
            cur = &mut node.next;
        }
    }
    fn remove_if(&mut self, mut pred: impl FnMut(&T) -> bool) -> Vec<T> {
        let mut removed = Vec::new();
        let mut cur = &mut self.head;
        while cur.is_some() {
            if pred(&cur.as_ref().unwrap().val) {
                let mut n = cur.take().unwrap();
                *cur = n.next.take();
                removed.push(n.val);
                self.len -= 1;
            } else {
                cur = &mut cur.as_mut().unwrap().next;
            }
        }
        removed
    }
    fn split_off(&mut self, at: usize) -> List<T> {
        let mut cur = &mut self.head;
        for _ in 0..at {
            match cur {
                Some(node) => cur = &mut node.next,
                None => break,
            }
        }
        let tail = cur.take();
        let n = self.len.saturating_sub(at);
        self.len -= n;
        List { head: tail, len: n }
    }
    fn append(&mut self, other: &mut List<T>) {
        let mut cur = &mut self.head;
        while let Some(node) = cur {
            cur = &mut node.next;
        }
        *cur = other.head.take();
        self.len += other.len;
        other.len = 0;
    }
    fn iter(&self) -> Iter<'_, T> {
        Iter { cur: self.head.as_deref() }
    }
    fn iter_mut(&mut self) -> IterMut<'_, T> {
        IterMut { cur: self.head.as_deref_mut() }
    }
    fn addrs(&self) -> Vec<usize> {
        let mut v = Vec::new();
        let mut cur = &self.head;
        while let Some(n) = cur {
            v.push(&**n as *const Node<T> as usize);
            cur = &n.next;
        }
        v
    }
    fn show(&self, label: &str) {
        let vals: Vec<&T> = self.iter().collect();
        println!("{label}: len {} {:?}", self.len, vals);
    }
}

impl<T: Debug + Ord> List<T> {
    fn insert_sorted(&mut self, val: T) {
        let mut cur = &mut self.head;
        while cur.as_ref().is_some_and(|n| n.val < val) {
            cur = &mut cur.as_mut().unwrap().next;
        }
        let rest = cur.take();
        *cur = Some(Box::new(Node { val, next: rest }));
        self.len += 1;
    }
}

impl<T> Drop for List<T> {
    fn drop(&mut self) {
        let mut cur = self.head.take();
        while let Some(mut n) = cur {
            cur = n.next.take();
        }
    }
}

struct Iter<'a, T> {
    cur: Option<&'a Node<T>>,
}
impl<'a, T> Iterator for Iter<'a, T> {
    type Item = &'a T;
    fn next(&mut self) -> Option<&'a T> {
        self.cur.map(|n| {
            self.cur = n.next.as_deref();
            &n.val
        })
    }
}

struct IterMut<'a, T> {
    cur: Option<&'a mut Node<T>>,
}
impl<'a, T> Iterator for IterMut<'a, T> {
    type Item = &'a mut T;
    fn next(&mut self) -> Option<&'a mut T> {
        self.cur.take().map(|n| {
            self.cur = n.next.as_deref_mut();
            &mut n.val
        })
    }
}

struct IntoIter<T: Debug>(List<T>);
impl<T: Debug> Iterator for IntoIter<T> {
    type Item = T;
    fn next(&mut self) -> Option<T> {
        self.0.pop_front()
    }
}

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
struct Loud(u32);
impl Drop for Loud {
    fn drop(&mut self) {
        println!("    drop Loud({})", self.0);
    }
}

fn ints() {
    println!("-- List<i32>");
    let mut l = List::new();
    for i in 1..=5 {
        l.push_front(i);
    }
    for i in 6..=8 {
        l.push_back(i * 10);
    }
    l.show("pushed");
    println!("pop_front {:?} pop_back {:?} peek {:?}", l.pop_front(), l.pop_back(), l.peek());
    if let Some(v) = l.peek_mut() {
        *v *= -1;
    }
    *l.nth_mut(3).unwrap() += 1000;
    println!("nth_mut(99) {:?}", l.nth_mut(99));
    l.show("edited");
    let before = l.addrs();
    l.reverse();
    let mut after = l.addrs();
    after.reverse();
    println!("reverse keeps nodes: {}", before == after);
    l.show("reversed");
    l.for_each_mut(|i, v| *v += i as i32 * 100);
    l.show("for_each_mut");
    for v in l.iter_mut() {
        *v = -*v;
    }
    l.show("iter_mut");
    let odd = l.remove_if(|v| v % 2 != 0);
    println!("removed odd {:?}", odd);
    l.show("evens");
    let addrs = l.addrs();
    let mut tail = l.split_off(2);
    l.show("front");
    tail.show("tail");
    tail.reverse();
    l.append(&mut tail);
    l.show("appended reversed tail");
    tail.show("emptied tail");
    let mut now = l.addrs();
    now[2..].reverse();
    println!("split/append keep nodes: {}", now == addrs);
    let sum: i32 = l.iter().sum();
    let max = l.iter().max();
    println!("sum {sum} max {:?} count {}", max, l.iter().count());
    while let Some(v) = l.pop_back() {
        print!("{v} ");
    }
    println!("| len {} head none {}", l.len, l.head.is_none());
    println!("pop on empty {:?} {:?}", l.pop_front(), l.pop_back());
    l.reverse();
    l.push_back(1);
    l.reverse();
    l.show("one element");
}

fn strings() {
    println!("-- List<String>, sorted inserts");
    let mut l: List<String> = List::new();
    for w in ["pear", "apple", "fig", "banana", "kiwi", "cherry", "apple"] {
        l.insert_sorted(w.to_string());
    }
    l.show("sorted");
    l.for_each_mut(|i, s| {
        if i % 2 == 0 {
            s.make_ascii_uppercase();
        }
    });
    l.show("upper evens");
    if let Some(s) = l.nth_mut(1) {
        s.push_str("-pie");
    }
    let long = l.remove_if(|s| s.len() > 5);
    println!("removed long {:?}", long);
    l.show("short");
    let joined: Vec<String> = IntoIter(l).collect();
    println!("into_iter {:?}", joined);
}

fn drops() {
    println!("-- drops");
    let mut l: List<Loud> = List::new();
    for i in 0..6 {
        l.push_back(Loud(i));
    }
    println!("  pop_front");
    let a = l.pop_front();
    println!("  remove_if even");
    let evens = l.remove_if(|v| v.0 % 2 == 0);
    println!("  removed {}", evens.len());
    drop(evens);
    println!("  drop popped");
    drop(a);
    l.insert_sorted(Loud(4));
    l.reverse();
    let vals: Vec<u32> = l.iter().map(|v| v.0).collect();
    println!("  list {:?}", vals);
    println!("  split and drop the tail");
    let t = l.split_off(1);
    drop(t);
    println!("  drop the list");
    drop(l);
    println!("  long list");
    let mut big: List<u64> = List::new();
    for i in 0..2000u64 {
        big.push_front(i * i);
    }
    big.reverse();
    let s: u64 = big.iter().sum();
    let third = big.iter().nth(3).copied();
    println!("  sum {s} third {:?} len {}", third, big.len);
    drop(big);
    println!("  done");
}

fn main() {
    ints();
    strings();
    drops();
}
