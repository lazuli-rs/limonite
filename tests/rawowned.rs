// Owning pointers (Rc, Box) stored in memory from std::alloc and read back, as small-vector crates do.
use std::alloc::{alloc, dealloc, Layout};
use std::rc::Rc;
fn main() {
    let one = Rc::new(String::from("one"));
    unsafe {
        let lay = Layout::array::<Rc<String>>(4).unwrap();
        let p = alloc(lay) as *mut Rc<String>;
        p.write(Rc::clone(&one));
        p.add(1).write(Rc::new(String::from("two")));
        println!("{} {} {}", *p.add(1), Rc::strong_count(&one), (&*p).len());
        // insert at the front: shift both right, then write slot 0
        std::ptr::copy(p, p.add(1), 2);
        p.write(Rc::new(String::from("zero")));
        println!("{} {} {} {}", *p, *p.add(1), *p.add(2), Rc::strong_count(&one));
        for i in 0..3 { drop(p.add(i).read()) }
        println!("{}", Rc::strong_count(&one));
        dealloc(p as *mut u8, lay);
        let bl = Layout::new::<[Box<u64>; 2]>();
        let q = alloc(bl) as *mut Box<u64>;
        q.write(Box::new(5)); q.add(1).write(Box::new(7));
        **q += 1;
        println!("{} {}", *q.read(), *q.add(1).read());
        dealloc(q as *mut u8, bl);
    }
}
