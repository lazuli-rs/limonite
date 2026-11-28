// reserving more than fits panics with "capacity overflow" (bytes' BytesMut::reserve test reaches this through Vec)
fn main() {
    let mut b: Vec<u8> = vec![1, 2, 3];
    b.reserve(std::hint::black_box(usize::MAX));
    println!("not reached {}", b.capacity());
}
