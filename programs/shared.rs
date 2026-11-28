use std::cell::RefCell;
use std::rc::{Rc, Weak};

struct Employee {
    name: String,
    boss: RefCell<Weak<Employee>>,
    reports: RefCell<Vec<Rc<Employee>>>,
}

impl Employee {
    fn new(name: &str) -> Rc<Employee> {
        Rc::new(Employee { name: name.to_string(), boss: RefCell::new(Weak::new()), reports: RefCell::new(Vec::new()) })
    }

    fn add_report(self: &Rc<Self>, other: Rc<Employee>) {
        *other.boss.borrow_mut() = Rc::downgrade(self);
        self.reports.borrow_mut().push(other);
    }

    fn headcount(&self) -> usize {
        1 + self.reports.borrow().iter().map(|r| r.headcount()).sum::<usize>()
    }

    fn chain(&self) -> String {
        match self.boss.borrow().upgrade() {
            Some(boss) => format!("{} < {}", self.name, boss.chain()),
            None => self.name.clone(),
        }
    }
}

impl Drop for Employee {
    fn drop(&mut self) {
        println!("bye {}", self.name);
    }
}

fn main() {
    let ceo = Employee::new("Ada");
    let cto = Employee::new("Grace");
    let dev = Employee::new("Linus");
    cto.add_report(dev.clone());
    ceo.add_report(cto);
    println!("{}", ceo.headcount());
    println!("{}", dev.chain());
    println!("{} {}", Rc::strong_count(&dev), Rc::weak_count(&ceo));
    drop(ceo);
    println!("{}", dev.chain());
}
