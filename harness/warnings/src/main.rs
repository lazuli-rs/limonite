// Calls that cannot work in the JS output, and code the backend does not support yet: each a warning at build time
// (harness/warnings.mjs checks them against expected.txt)
#[derive(Debug, Clone, Copy, PartialEq)] #[repr(u64)] enum Long { Small = 3, Huge = 0xdead_beef_cafe_f00d }
#[inline(never)] fn files() -> bool { std::fs::read_to_string("x.txt").is_ok() }
#[inline(never)] fn catching() -> bool { std::panic::catch_unwind(|| 5).is_ok() }
#[inline(never)] fn procs() -> bool { std::process::Command::new("ls").status().is_ok() }
#[inline(never)] fn net() -> bool { std::net::TcpStream::connect("127.0.0.1:80").is_ok() }
#[inline(never)] fn cwd() -> bool { std::env::current_dir().is_ok() }
#[inline(never)] fn threads() -> bool { std::thread::spawn(|| 1).join().is_ok() }
#[inline(never)] fn wide() -> bool { std::hint::black_box([Long::Small, Long::Huge])[1] == Long::Huge }
fn main() {
    let n = std::env::args().count();
    println!("{} {} {} {} {} {} {}", files(), catching(), procs(), net(), cwd(), n > 5 && threads(), n > 5 && wide());
}
