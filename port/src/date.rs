//! `Date`: JS's own on the web; natively, the system clock.

/// JS's `Date` (so far: `Date.now()`).
pub struct Date;
impl Date {
    /// `Date.now()`: milliseconds since 1970-01-01 UTC, whole, as JS gives them. On the web the global's, read at each
    /// call (so fake timers, vitest's `vi.setSystemTime`, are seen); natively the system clock.
    pub fn now() -> f64 { imp::now() }
}

#[cfg(not(limonite))]
mod imp {
    use std::time::{SystemTime, UNIX_EPOCH};
    pub fn now() -> f64 {
        match SystemTime::now().duration_since(UNIX_EPOCH) { Ok(d) => d.as_millis() as f64, Err(e) => -(e.duration().as_millis() as f64) }
    }
}
#[cfg(limonite)]
mod imp {
    unsafe extern "C" {
        #[link_name = "js:= Date.now()"]
        fn date_now() -> f64;
    }
    pub fn now() -> f64 { unsafe { date_now() } }
}
