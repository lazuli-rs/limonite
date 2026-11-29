// T22 (docs/TORTURE.md): intrusive doubly linked lists with container_of (offset_of! back from a link field) and raw pointers, over items in a Vec, in Boxes and in two lists at once
use std::mem::{offset_of, size_of};
use std::ptr::{self, null_mut};

#[derive(Debug)]
struct Link { prev: *mut Link, next: *mut Link }

// an item in two lists at once: by `all` and by `hot`; the links are not the first field
#[derive(Debug)]
struct Item {
    id: u32,
    weight: u64,
    all: Link,
    tag: u8,
    hot: Link,
    name: String,
}

// a sentinel-headed circular list; the head is a bare Link, never an Item
struct List { head: *mut Link, len: usize }

impl List {
    fn new() -> List {
        let head = Box::into_raw(Box::new(Link { prev: null_mut(), next: null_mut() }));
        unsafe { (*head).prev = head; (*head).next = head; }
        List { head, len: 0 }
    }
    unsafe fn insert_after(&mut self, at: *mut Link, l: *mut Link) {
        unsafe {
            let next = (*at).next;
            (*l).prev = at;
            (*l).next = next;
            (*next).prev = l;
            (*at).next = l;
        }
        self.len += 1;
    }
    unsafe fn push_back(&mut self, l: *mut Link) { unsafe { self.insert_after((*self.head).prev, l) } }
    unsafe fn push_front(&mut self, l: *mut Link) { unsafe { self.insert_after(self.head, l) } }
    unsafe fn unlink(&mut self, l: *mut Link) {
        unsafe {
            (*(*l).prev).next = (*l).next;
            (*(*l).next).prev = (*l).prev;
            (*l).prev = null_mut();
            (*l).next = null_mut();
        }
        self.len -= 1;
    }
    unsafe fn first(&self) -> Option<*mut Link> { unsafe { let n = (*self.head).next; if n == self.head { None } else { Some(n) } } }
    unsafe fn links(&self, backwards: bool) -> Vec<*mut Link> {
        let mut out = Vec::new();
        unsafe {
            let mut cur = if backwards { (*self.head).prev } else { (*self.head).next };
            while cur != self.head {
                out.push(cur);
                cur = if backwards { (*cur).prev } else { (*cur).next };
            }
        }
        out
    }
}
impl Drop for List { fn drop(&mut self) { unsafe { drop(Box::from_raw(self.head)); } } }

// container_of: from a pointer to the `all` or `hot` field back to its Item
unsafe fn item_of_all(l: *mut Link) -> *mut Item { unsafe { l.byte_sub(offset_of!(Item, all)).cast::<Item>() } }
unsafe fn item_of_hot(l: *mut Link) -> *mut Item { unsafe { (l as *mut u8).sub(offset_of!(Item, hot)) as *mut Item } }

unsafe fn show(tag: &str, list: &List, hot: bool, base: *mut Item) {
    unsafe {
        let fwd: Vec<String> = list.links(false).into_iter().map(|l| {
            let it = if hot { item_of_hot(l) } else { item_of_all(l) };
            // an item in the Vec is shown with its index, found from its address
            let idx = (it as usize).wrapping_sub(base as usize) / size_of::<Item>();
            let pos = if (it as usize) >= base as usize && idx < 6 { format!("v{idx}") } else { "box".into() };
            format!("{}:{}:{}:{}", (*it).id, (*it).name, (*it).weight, pos)
        }).collect();
        let back: Vec<u32> = list.links(true).into_iter().map(|l| (*if hot { item_of_hot(l) } else { item_of_all(l) }).id).collect();
        println!("{tag}: len {} [{}] back {:?}", list.len, fwd.join(" "), back);
    }
}

fn mk(id: u32, name: &str) -> Item {
    Item { id, weight: (id as u64) << 33 | 0xbeef, all: Link { prev: null_mut(), next: null_mut() }, tag: id as u8 * 3, hot: Link { prev: null_mut(), next: null_mut() }, name: name.to_string() }
}

fn main() {
    println!("layout: size {} offsets id {} weight {} all {} tag {} hot {} name {}", size_of::<Item>(), offset_of!(Item, id),
        offset_of!(Item, weight), offset_of!(Item, all), offset_of!(Item, tag), offset_of!(Item, hot), offset_of!(Item, name));
    let mut store: Vec<Item> = ["a", "b", "c", "d", "e", "f"].iter().enumerate().map(|(i, n)| mk(i as u32, n)).collect();
    let base: *mut Item = store.as_mut_ptr();
    let mut all = List::new();
    let mut hot = List::new();
    unsafe {
        // the field pointers come from the item's raw pointer, so container_of may reach the whole item
        for i in 0..6 {
            let it = base.add(i);
            let l = &raw mut (*it).all;
            if i % 2 == 0 { all.push_back(l) } else { all.push_front(l) }
            // every field pointer agrees with the item's address plus the field's offset
            let ok = l as usize - it as usize == offset_of!(Item, all) && item_of_all(l) == it
                && (&raw mut (*it).hot) as usize - it as usize == offset_of!(Item, hot)
                && (it as usize - base as usize) == i * size_of::<Item>();
            println!("item {i} addresses consistent {ok}");
        }
        show("all", &all, false, base);
        for i in [4usize, 1, 5] { hot.push_back(&raw mut (*base.add(i)).hot); }
        show("hot", &hot, true, base);

        // items in Boxes join the same lists
        let mut boxed: Vec<*mut Item> = (10..13).map(|i| Box::into_raw(Box::new(mk(i, &format!("x{i}"))))).collect();
        all.insert_after(&raw mut (*base.add(3)).all, &raw mut (*boxed[0]).all);
        all.push_front(&raw mut (*boxed[1]).all);
        hot.push_front(&raw mut (*boxed[2]).hot);
        hot.insert_after(&raw mut (*base.add(1)).hot, &raw mut (*boxed[0]).hot);
        show("all+boxes", &all, false, base);
        show("hot+boxes", &hot, true, base);

        // mutate through container_of, read through the Vec and through the Box
        for l in hot.links(false) {
            let it = item_of_hot(l);
            (*it).weight = (*it).weight.wrapping_mul(0x1_0000_0001).rotate_left(7);
            (*it).name.push('!');
            (*it).tag ^= 0x80;
        }
        println!("through vec: {}", (0..6).map(|i| { let it = base.add(i); format!("{}={:#x}/{}/{}", (*it).name, (*it).weight, (*it).tag, (*it).id) }).collect::<Vec<_>>().join(" "));
        println!("through boxes: {}", boxed.iter().map(|&b| format!("{}={:#x}/{}", (*b).name, (*b).weight, (*b).tag)).collect::<Vec<_>>().join(" "));

        // unlink from the middle, the front and the back
        all.unlink(&raw mut (*base.add(2)).all);
        let f = all.first().unwrap();
        all.unlink(f);
        let back = (*all.head).prev;
        all.unlink(back);
        hot.unlink(&raw mut (*boxed[0]).hot);
        show("all after unlinks", &all, false, base);
        show("hot after unlinks", &hot, true, base);
        println!("unlinked are null {} {}", (*base.add(2)).all.next.is_null(), (*boxed[0]).hot.prev.is_null());

        // sort the `all` list by weight by relinking (insertion sort on links), stable for equal keys
        let links = all.links(false);
        for &l in &links { all.unlink(l); }
        for &l in &links {
            let w = (*item_of_all(l)).weight;
            let mut at = (*all.head).prev;
            while at != all.head && (*item_of_all(at)).weight > w { at = (*at).prev; }
            all.insert_after(at, l);
        }
        show("all sorted", &all, false, base);
        // reverse in place by swapping prev and next of every node and the head
        let mut cur = all.head;
        loop {
            let n = (*cur).next;
            ptr::swap(&raw mut (*cur).prev, &raw mut (*cur).next);
            cur = n;
            if cur == all.head { break; }
        }
        show("all reversed", &all, false, base);

        // swap two items' contents in the Vec through ptr::swap of their non-link fields; the lists keep the slots
        ptr::swap(&raw mut (*base.add(0)).name, &raw mut (*base.add(5)).name);
        ptr::swap(&raw mut (*base.add(0)).weight, &raw mut (*base.add(5)).weight);
        show("after swapping fields of v0 and v5", &all, false, base);
        show("hot at end", &hot, true, base);

        // empty the lists, then free the boxes
        for l in all.links(false) { all.unlink(l); }
        for l in hot.links(false) { hot.unlink(l); }
        println!("emptied {} {} {:?}", all.len, hot.len, all.first());
        for b in boxed { let it = Box::from_raw(b); println!("free box {} {}", it.id, it.name); }
    }
    drop(all);
    drop(hot);
    println!("store after: {:?}", store.iter().map(|it| (it.id, it.name.as_str(), it.tag)).collect::<Vec<_>>());
    store.clear();
}
