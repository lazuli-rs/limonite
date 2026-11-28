#[derive(Clone, Debug, PartialEq)]
struct Item {
    name: String,
    price: u32,
    qty: u32,
}

enum Action {
    Add { name: String, price: u32 },
    Remove(String),
    SetQty(String, u32),
    Clear,
}

#[derive(Default)]
struct Cart {
    items: Vec<Item>,
}

impl Cart {
    fn find(&mut self, name: &str) -> Option<&mut Item> {
        self.items.iter_mut().find(|i| i.name == name)
    }

    fn apply(&mut self, action: Action) -> Result<(), String> {
        match action {
            Action::Add { name, price } => {
                if let Some(item) = self.find(&name) {
                    item.qty += 1;
                } else {
                    self.items.push(Item { name, price, qty: 1 });
                }
                Ok(())
            }
            Action::Remove(name) => {
                let before = self.items.len();
                self.items.retain(|i| i.name != name);
                if self.items.len() == before { Err(format!("no such item: {name}")) } else { Ok(()) }
            }
            Action::SetQty(name, qty) => {
                let item = self.find(&name).ok_or_else(|| format!("no such item: {name}"))?;
                item.qty = qty;
                Ok(())
            }
            Action::Clear => {
                self.items.clear();
                Ok(())
            }
        }
    }

    fn total(&self) -> u32 {
        self.items.iter().map(|i| i.price * i.qty).sum()
    }
}

fn main() {
    let mut cart = Cart::default();
    let actions = vec![
        Action::Add { name: "tea".to_string(), price: 450 },
        Action::Add { name: "cake".to_string(), price: 700 },
        Action::Add { name: "tea".to_string(), price: 450 },
        Action::SetQty("cake".to_string(), 3),
        Action::Remove("pie".to_string()),
        Action::Remove("cake".to_string()),
        Action::Clear,
    ];
    for action in actions {
        if let Err(e) = cart.apply(action) {
            println!("error: {e}");
        }
        println!("{} items, total {}", cart.items.len(), cart.total());
    }
}
