use boa_engine::{Context,Source};
fn main(){
 let src=std::fs::read_to_string(std::env::args().nth(1).unwrap()).unwrap();
 let mut c=Context::default();
 match c.eval(Source::from_bytes(&src)){ Ok(v)=>println!("{}",v.to_string(&mut c).unwrap().to_std_string_escaped()), Err(e)=>println!("ERR {e}") }
}
