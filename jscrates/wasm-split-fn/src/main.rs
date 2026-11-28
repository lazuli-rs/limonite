//! Calls the #[wasm] functions from ordinary code: on the web the first call loads wasm_split_fn.wasm.
//! With WASM_SPLIT_PANIC=1 it ends with a panic inside wasm (poison.mjs checks what JS sees then).
use wasm_split_fn::{checksum, histogram, mix, normalize, run_lengths, shout, word_count};

fn main() {
    let panic = std::env::var("WASM_SPLIT_PANIC").is_ok_and(|v| v == "1");
    port::spawn_local(async move {
        println!("checksum(\"Wikipedia\") = {:#010x}", checksum(b"Wikipedia").await);
        let big: Vec<u8> = (0..100_000u32).map(|i| (i * 7 % 251) as u8).collect();
        println!("checksum(100000 bytes) = {:#010x}", checksum(&big).await);
        println!("word_count = {}", word_count("  héllo wörld\t— ünïcode\nlines  ").await);
        println!("word_count(\"\") = {}", word_count("").await);
        let values = [0.5, 1.5, 2.5, 2.75, 9.0, -1.0, 3.25];
        println!("histogram = {:?}", histogram(&values, 4).await);
        println!("histogram(empty) = {:?}", histogram(&[], 3).await);
        let mut v = [2.0f32, -8.0, 4.0, 1.0];
        normalize(&mut v).await;
        println!("normalize = {v:?}");
        println!("shout = {}", shout(String::from("grüße")).await);
        println!("mix = {:#x}", mix(-3, u64::MAX - 5, true, 13).await);
        println!("mix = {:#x}", mix(i64::MIN, 1, false, -1).await);
        println!("run_lengths = {:?}", run_lengths(b"aaabccdddd".to_vec()).await);
        if panic {
            // Rust code due after the panic: on the web it is refused (RustPoisoned); natively the process is gone
            port::set_timeout(|| println!("not reached: a timer after the panic"), 50.0);
            println!("calling histogram with a NaN");
            let r = histogram(&[1.0, f64::NAN], 2).await;
            println!("not reached: {r:?}");
        } else {
            println!("done");
        }
    });
    // natively: runs the task (on the web the host's event loop does, and this returns at once)
    port::run();
}
