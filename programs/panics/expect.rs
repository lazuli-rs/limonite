fn parse(s: &str) -> Result<i32, String> { if s.len() > 2 { Err(format!("{s} is too long")) } else { Ok(1) } }
fn main() { println!("{}", parse("ab").unwrap()); println!("{}", parse("abc").expect("bad input")); }
