//! Code splitting (port::split!): on the web, each split point's function and what only it reaches load from a
//! chunk of their own; natively the functions are there already. Same output either way (expected.out); test.mjs
//! checks where the code went.
use port::{spawn_local, split};

/// both chunks use it: it goes into the module that loads first
fn shared(x: u32) -> String { ["shared ", &x.to_string()].concat() }
/// only the first chunk reaches this
fn only_a() -> String { let v: Vec<u64> = (1..=10).map(|i| i * i).collect(); ["MARKER_ONLY_A ", &v.iter().sum::<u64>().to_string(), " ", &shared(1)].concat() }
fn only_b(n: u32) -> String { ["MARKER_ONLY_B ", &n.to_string(), " ", &shared(2)].concat() }
/// a chunk with a split point of its own
fn starts_nested() {
    spawn_local(async {
        let n = split!(nested as fn() -> &'static str).await.unwrap();
        println!("{}", n());
    })
}
fn nested() -> &'static str { "MARKER_NESTED" }
/// the first module calls it too: not split (the build says so)
fn also_main() -> u32 { 7 }

fn main() {
    println!("start {}", also_main());
    spawn_local(async {
        let a = split!(only_a as fn() -> String).await.unwrap();
        println!("{}", a());
        let b = split!(only_b as fn(u32) -> String).await.unwrap();
        println!("{}", b(5));
        let m = split!(also_main as fn() -> u32).await.unwrap();
        println!("main's {}", m());
        let s = split!(starts_nested as fn()).await.unwrap();
        s();
    });
    port::run();
}
