fn main() { println!("leaving"); if std::hint::black_box(true) { std::process::exit(3); } println!("never"); }
