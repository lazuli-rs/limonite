struct Node {
    value: i32,
    next: Option<Box<Node>>,
}

struct List {
    head: Option<Box<Node>>,
    len: usize,
}

impl List {
    fn new() -> Self {
        List { head: None, len: 0 }
    }

    fn push_front(&mut self, value: i32) {
        let next = self.head.take();
        self.head = Some(Box::new(Node { value, next }));
        self.len += 1;
    }

    fn push_back(&mut self, value: i32) {
        let mut cur = &mut self.head;
        while let Some(node) = cur {
            cur = &mut node.next;
        }
        *cur = Some(Box::new(Node { value, next: None }));
        self.len += 1;
    }

    fn pop_front(&mut self) -> Option<i32> {
        self.head.take().map(|node| {
            self.head = node.next;
            self.len -= 1;
            node.value
        })
    }

    fn reverse(&mut self) {
        let mut prev = None;
        let mut cur = self.head.take();
        while let Some(mut node) = cur {
            cur = node.next.take();
            node.next = prev;
            prev = Some(node);
        }
        self.head = prev;
    }

    fn sum(&self) -> i32 {
        let mut total = 0;
        let mut cur = &self.head;
        while let Some(node) = cur {
            total += node.value;
            cur = &node.next;
        }
        total
    }
}

fn main() {
    let mut list = List::new();
    for i in 1..=5 {
        list.push_back(i * 10);
    }
    list.push_front(5);
    list.reverse();
    println!("{} {}", list.len, list.sum());
    while let Some(v) = list.pop_front() {
        println!("{v}");
    }
    println!("{}", list.len);
}
