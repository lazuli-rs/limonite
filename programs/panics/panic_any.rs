// std::panic::panic_any with a String payload: the message is the string, as with panic!
fn main() {
    println!("before");
    let n = std::hint::black_box(3);
    if n == 3 { std::panic::panic_any(format!("custom payload {n}")) }
    println!("not reached");
}
