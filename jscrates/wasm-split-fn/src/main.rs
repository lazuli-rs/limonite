//! Calls the #[wasm] functions from ordinary code: on the web the first call loads wasm_split_fn.wasm.
//! With WASM_SPLIT_PANIC=1 it ends with a panic inside wasm (poison.mjs checks what JS sees then).
use wasm_split_fn::*;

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
        // every type that crosses, at its extremes (T36)
        println!("ints8 {} {}", ints8(255, -128).await, ints8(0, -1).await);
        println!("ints16 {} {}", ints16(65535, -32768).await, ints16(0, 32767).await);
        println!("ints32 {:#x} {:#x}", ints32(u32::MAX, i32::MIN).await, ints32(0, -1).await);
        println!("ints64 {} {}", ints64(u64::MAX, i64::MIN).await, ints64(1 << 63, -1).await);
        println!("u64 {} {} i64 {} {}", echo_u64(u64::MAX).await, echo_u64((1 << 53) + 1).await, echo_i64(i64::MIN).await, echo_i64(-1).await);
        println!("usize {}", echo_usize(u32::MAX as usize).await);
        for x in [0.1f32, -0.0, f32::MAX, f32::MIN_POSITIVE, 1e-45, f32::INFINITY] { print!("{:#010x} ", echo_f32(x).await.to_bits()) }
        println!("f32 nan {}", echo_f32(f32::NAN).await.is_nan());
        for x in [0.1f64, -0.0, f64::MAX, 5e-324, f64::NEG_INFINITY] { print!("{:#018x} ", echo_f64(x).await.to_bits()) }
        println!("f64 nan {}", echo_f64(f64::NAN).await.is_nan());
        println!("not {} {}", not(true).await, not(false).await);
        for s in ["", "abc", "é😀", "\u{feff}x", "a\0b", "\u{10ffff}"] { print!("{} | ", seen(s).await) }
        println!();
        println!("echo_string {:?} {:?}", echo_string(String::new()).await, echo_string("ß\u{0}😀".repeat(3)).await);
        println!("lens {} {}", lens(&[], &[], &[], &[]).await, lens(&[1], &[1, 2], &[1, 2, 3], &[1.0; 4]).await);
        let mut v = [1, -2, i32::MIN, i32::MAX];
        negate_all(&mut v).await;
        let mut e: [i32; 0] = [];
        negate_all(&mut e).await;
        println!("negate_all {v:?} {e:?}");
        println!("f64_bits {:x?}", f64_bits(vec![-0.0, f64::NAN, f64::from_bits(0x7ff4_0000_0000_0001), 1.0]).await);
        println!("rev_f32 {:?} rev_i8 {:?} {:?}", rev_f32(vec![1.5, -0.0, f32::MIN]).await, rev_i8(vec![-128, 0, 127]).await, rev_i8(vec![]).await);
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
