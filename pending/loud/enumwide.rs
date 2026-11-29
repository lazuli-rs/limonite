// loud: enum Long with a discriminant wider than 32 bits
// An enum's discriminants are 32-bit JS numbers: one wider is refused where it is used, not kept imprecisely
#[derive(Debug, Clone, Copy, PartialEq)] #[repr(u64)] enum Long { Small = 3, Huge = 0xdead_beef_cafe_f00d }
fn main() { let x = std::hint::black_box([Long::Small, Long::Huge])[1]; println!("{:?} {}", x, x == Long::Huge); }
