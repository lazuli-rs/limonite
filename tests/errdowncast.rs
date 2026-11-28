// Downcasting errors: Box<dyn Error> and &dyn Error (std's Error::type_id), and through a generic wrapper.
use std::error::Error;
use std::fmt;
#[derive(Debug)] struct MyErr(u32);
impl fmt::Display for MyErr { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { write!(f, "my {}", self.0) } }
impl Error for MyErr {}
#[derive(Debug)] struct Other;
impl fmt::Display for Other { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { f.write_str("other") } }
impl Error for Other {}
fn make(n: u32) -> Box<dyn Error + Send + Sync> { if n > 0 { Box::new(MyErr(n)) } else { Box::new(Other) } }
fn main() {
    let e = make(7);
    println!("{} {:?} {:?}", e.is::<MyErr>(), e.downcast_ref::<MyErr>().map(|m| m.0), e.downcast_ref::<Other>().is_some());
    let o: &dyn Error = &Other;
    println!("{} {}", o.is::<Other>(), o.is::<MyErr>());
    match make(3).downcast::<MyErr>() { Ok(b) => println!("got {}", b.0), Err(e) => println!("not mine: {e}") }
    match make(0).downcast::<MyErr>() { Ok(b) => println!("got {}", b.0), Err(e) => println!("not mine: {e}") }
    let io = std::io::Error::other(MyErr(9));
    println!("{:?}", io.get_ref().and_then(|e| e.downcast_ref::<MyErr>()).map(|m| m.0));
    // fmt::Arguments::as_str: Some for a literal, None once there is anything to format
    let n = 4;
    println!("{:?} {:?} {:?}", format_args!("lit").as_str(), format_args!("n={n}").as_str(), format_args!("{}", "x").as_str());
    let s = format!("{}", format_args!("inner {}", 1));
    println!("{s} {}", std::fmt::format(format_args!("plain")));
}
