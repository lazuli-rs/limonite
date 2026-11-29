//! Rewrite of rand 0.9.5 `src/distr/uniform_float.rs` `tests::test_float_assertions` (docs/TEST-CORPUS.md): upstream
//! it is `#[cfg(all(feature = "std", panic = "unwind"))]` though it catches no panic (every check is an `Err`). Here it
//! runs through rand's public API, for f32 and f64 (upstream's lanes are its private SIMD helpers; for a scalar there
//! is one lane, the value itself), with a seeded generator in place of its private test one.
use rand::distr::uniform::{SampleUniform, Uniform, UniformSampler};
use rand::{rngs::StdRng, SeedableRng};

fn range<T: SampleUniform>(low: T, high: T) -> Result<T, rand::distr::uniform::Error> {
    let mut rng = StdRng::seed_from_u64(253);
    T::Sampler::sample_single(low, high, &mut rng)
}

macro_rules! t {
    ($f:ident) => {{
        let v: &[($f, $f)] = &[
            ($f::NAN, 0.0), (1.0, $f::NAN), ($f::NAN, $f::NAN), (1.0, 0.5), ($f::MAX, -$f::MAX),
            ($f::INFINITY, $f::INFINITY), ($f::NEG_INFINITY, $f::NEG_INFINITY), ($f::NEG_INFINITY, 5.0),
            (5.0, $f::INFINITY), ($f::NAN, $f::INFINITY), ($f::NEG_INFINITY, $f::NAN), ($f::NEG_INFINITY, $f::INFINITY),
        ];
        for &(low, high) in v.iter() {
            assert!(range(low, high).is_err(), "{low} {high}");
            assert!(Uniform::new(low, high).is_err(), "{low} {high}");
            assert!(Uniform::new_inclusive(low, high).is_err(), "{low} {high}");
            assert!(Uniform::new(low, low).is_err(), "{low}");
        }
    }};
}

#[test]
fn float_assertions() {
    t!(f32);
    t!(f64);
}
