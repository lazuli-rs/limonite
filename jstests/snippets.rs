// js: snippets: an argument after `new` that is a call, and a snippet local named like the argument
// (checked against snippets.out)
unsafe extern "C" {
    #[link_name = "js:once = (globalThis.getClass = () => class { constructor(x) { this.x = x * 2; } })"]
    safe fn install();
    #[link_name = "js:#getClass"]
    safe fn get_class() -> js::JsValue;
    #[link_name = "js:= new $0($1).x"]
    safe fn construct_x(class: js::JsValue, x: f64) -> f64;
    #[link_name = "js:= (() => { const v = $0; return v + 1; })()"]
    safe fn plus1(x: f64) -> f64;
    #[link_name = "js:= [1, 2].map((v) => v * $0).join(\",\")"]
    safe fn times(v: f64) -> String;
}

#[inline(never)]
fn twice(v: f64) -> f64 { plus1(v) + plus1(v * 2.0) }

fn main() {
    install();
    println!("{}", construct_x(get_class(), 3.0));
    let v = std::hint::black_box(41.0);
    println!("{} {}", plus1(v), twice(v));
    println!("{}", times(v));
}
