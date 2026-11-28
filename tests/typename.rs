// std::any::type_name: the same text as a native build (functions, generic types, references, closures' owners)
use std::any::type_name;
mod inner { pub struct Thing<T>(pub T); pub fn page() -> u32 { 1 } }
fn name_of<T>(_: T) -> &'static str { type_name::<T>() }
fn main() {
    println!("{}", type_name::<u32>());
    println!("{}", type_name::<&str>());
    println!("{}", type_name::<Vec<Option<i64>>>());
    println!("{}", type_name::<inner::Thing<String>>());
    println!("{}", name_of(inner::page));
    println!("{}", name_of(main));
    println!("{}", type_name::<fn(u8) -> bool>());
    println!("{}", type_name::<(u8, [u16; 3], &[char])>());
    let _ = inner::Thing(0u8).0;
}
