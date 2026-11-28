//! The same assertions natively (`cargo test`) and on the web (`limonite test`, where the functions run in wasm).
use port::test_async;
use wasm_split_fn::*;

#[test]
fn checksum_matches_adler32() {
    test_async(async {
        assert_eq!(checksum(b"Wikipedia").await, 0x11E6_0398);
        assert_eq!(checksum(b"").await, 1);
        let big: Vec<u8> = (0..100_000u32).map(|i| (i * 7 % 251) as u8).collect();
        assert_eq!(checksum(&big).await, checksum(&big[..]).await);
    })
}

#[test]
fn word_count_is_unicode_aware() {
    test_async(async {
        assert_eq!(word_count("one two  three").await, 3);
        assert_eq!(word_count("\u{3000}ünï\u{2003}côdé\n").await, 2);
        assert_eq!(word_count("").await, 0);
    })
}

#[test]
fn histogram_buckets() {
    test_async(async {
        assert_eq!(histogram(&[0.0, 1.0, 2.0, 3.0, 4.0], 2).await, vec![2, 3]);
        assert_eq!(histogram(&[5.0, 5.0], 3).await, vec![2, 0, 0]);
        assert_eq!(histogram(&[], 1).await, vec![0]);
    })
}

#[test]
fn other_boundary_types() {
    test_async(async {
        let mut v = [1.0f32, -4.0, 2.0];
        normalize(&mut v).await;
        assert_eq!(v, [0.25, -1.0, 0.5]);
        assert_eq!(shout("abc".into()).await, "ABC!");
        assert_eq!(mix(0, 7, false, 0).await, 7);
        assert_eq!(mix(1, 0, true, 0).await, !0x9E37_79B9_7F4A_7C15);
        assert_eq!(run_lengths(vec![]).await, Vec::<u16>::new());
        assert_eq!(run_lengths(vec![9; 3]).await, vec![3]);
    })
}

// the panic message is the same on both targets: natively Rust's, on the web the wasm hook's
#[test]
#[should_panic(expected = "histogram: values must be finite, got NaN")]
fn a_panic_in_wasm_is_a_rust_panic() {
    test_async(async { histogram(&[1.0, f64::NAN], 2).await; })
}

// a test after the panic still works: on the web the trapped instance was dropped, and this one gets a new one
#[test]
fn after_a_panic_a_fresh_instance() {
    test_async(async { assert_eq!(histogram(&[1.0], 1).await, vec![1]); })
}
