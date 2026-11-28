#![crate_type="lib"]
pub struct Item{pub name:String,pub price:u32,pub qty:u32}
#[no_mangle] pub fn total_iter(items:&[Item])->u32{ items.iter().map(|i|i.price*i.qty).sum() }
#[no_mangle] pub fn total_index(items:&[Item])->u32{ let mut t=0; for i in 0..items.len(){ t+=items[i].price*items[i].qty } t }
#[no_mangle] pub fn avg(items:&[Item])->u32{ let mut t=0; for it in items{ t+=it.price } t/(items.len() as u32) }
#[no_mangle] pub fn pick(items:&mut Vec<Item>,i:usize)->Item{ items.swap_remove(i) }
#[no_mangle] pub fn consume(items:Vec<Item>)->usize{ items.len() }
