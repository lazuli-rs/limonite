// Rust types whose names are JS's own (BigInt, Number, Math): their methods have effects and must not be dropped.
struct BigInt { v: Vec<u32> }
impl BigInt { fn push_digit(&mut self, d: u32) { self.v.push(d) } fn double(&mut self) { for x in &mut self.v { *x *= 2 } } }
struct Number(f64);
impl Number { fn add(&mut self, x: f64) { self.0 += x } }
struct Math { calls: u32 }
impl Math { fn tick(&mut self) { self.calls += 1 } }
fn main() {
    let mut b = BigInt { v: vec![] };
    b.push_digit(3); b.push_digit(5); b.double();
    let mut n = Number(1.5); n.add(2.0); n.add(0.25);
    let mut m = Math { calls: 0 }; for _ in 0..4 { m.tick() }
    println!("{:?} {} {}", b.v, n.0, m.calls);
}
