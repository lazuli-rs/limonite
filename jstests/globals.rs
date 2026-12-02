// js: a template names a global (`shout($0)`, `#tally`): a Rust function or local of the same name must not take
// its place (Lazuli's `lazuli::dom::alert` and a template `alert($0)`: the template called the Rust function,
// which called the template again). (checked against globals.out)
unsafe extern "C" {
    #[link_name = "js:once = (globalThis.shout = (s) => console.log(\"global shout: \" + s), globalThis.tally = { n: 0 })"]
    safe fn install();
    #[link_name = "js:= (shout($0), undefined)"]
    safe fn shout_js(s: &str);
    #[link_name = "js:val#tally"]
    safe fn tally_js() -> js::JsValue;
    #[link_name = "js:= (tally.n += $0, tally.n)"]
    safe fn add(n: f64) -> f64;
}

/// a Rust function named like the global the template calls
#[inline(never)]
pub fn shout(s: &str) { println!("rust shout, then:"); shout_js(s) }

#[inline(never)]
fn count(by: f64) -> f64 {
    // a local named like the global the template reads
    let tally = by * 2.0;
    add(tally)
}

fn main() {
    install();
    shout("hello");
    println!("{} {}", count(1.0), count(2.5));
    let _ = tally_js();
}
