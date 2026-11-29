"""Copies the pinned std sources and patches them.

Most patches simplify loops that std hand-tunes for LLVM; those are for speed only, and everything must also work
without them. The environment and time patches (std/src/sys/env/unsupported.rs, std/src/sys/time/unsupported.rs) are the exception:
they change behaviour, and the backend needs them. Only things that genuinely work in JS are patched in; the rest of std's fallback for this target
(threads, sleep, files) is left to fail as it does."""
import os, re, shutil, subprocess, sys
src = subprocess.check_output(["rustc", "+nightly-2026-11-24", "--print", "sysroot"], text=True).strip() + "/lib/rustlib/src/rust"
dst = sys.argv[1]
if not os.path.exists(dst): shutil.copytree(src, dst, symlinks=True)
lib = dst + "/library/"
def rd(p): return open(src + "/library/" + p).read()      # always patch from the original
def wr(p, s): open(lib + p, "w").write(s)
def remove_fn(s, name):
    m = re.search(r"\n( *(?:#\[[^\n]*\]\n *)*)(?:unsafe )?fn " + name + r"\b", s)
    assert m, name
    i = s.index("{", m.end()); d = 1; j = i + 1
    while d: d += {"{": 1, "}": -1}.get(s[j], 0); j += 1
    return s[:m.start()] + s[j:]
p = "core/src/slice/iter/macros.rs"; s = rd(p)
a = s.index("            fn fold<B, F>(self, init: B, mut f: F) -> B"); i = s.index("{", a); d = 1; j = i + 1
while d: d += {"{": 1, "}": -1}.get(s[j], 0); j += 1
s = s[:a] + "            fn fold<B, F>(mut self, init: B, mut f: F) -> B\n                where F: FnMut(B, Self::Item) -> B,\n            {\n                let mut acc = init;\n                while let Some(x) = self.next() { acc = f(acc, x); }\n                acc\n            }" + s[j:]
wr(p, s)
p = "alloc/src/vec/into_iter.rs"; s = rd(p)
for f in ["fold", "try_fold"]: s = remove_fn(s, f)
wr(p, s)
p = "core/src/array/iter.rs"; s = rd(p)
for f in ["fold", "try_fold", "rfold", "try_rfold"]: s = remove_fn(s, f)
wr(p, s)
def set_body(s, sig, body, nth=0):
    i = -1
    for _ in range(nth + 1): i = s.index(sig, i + 1)
    a = s.index("{", i + len(sig) - 1); d = 1; j = a + 1
    while d: d += {"{": 1, "}": -1}.get(s[j], 0); j += 1
    return s[:a] + "{ " + body + " }" + s[j:]
p = "alloc/src/vec/spec_from_iter_nested.rs"; s = rd(p)
for k in range(2): s = set_body(s, "fn from_iter(mut iterator: I) -> Self" if k == 0 else "fn from_iter(iterator: I) -> Self", "let mut v = Vec::new(); for x in iterator { v.push(x) } v")
wr(p, s)
p = "alloc/src/vec/mod.rs"; s = rd(p)
s = set_body(s, "fn extend_desugared<I: Iterator<Item = T>>(&mut self, mut iterator: I)", "for x in iterator { self.push(x) }")
s = set_body(s, "fn extend_trusted(&mut self, iterator: impl iter::TrustedLen<Item = T>)", "for x in iterator { self.push(x) }")
wr(p, s)
# ---- HashMap: 32-bit groups (wasm32 normally picks 64-bit ones). Internal to hashbrown.
import glob
def find_hashbrown(): return sorted(glob.glob(os.path.join(os.environ.get("CARGO_HOME", os.path.expanduser("~/.cargo")), "registry/src/index.crates.io-*/hashbrown-0.17.1")))
# (std's own dependencies, fetched by cargo when this machine has none yet: its lock file pins hashbrown 0.17.1)
if not find_hashbrown():
    subprocess.check_call(["cargo", "+nightly-2026-11-24", "fetch", "--locked", "--manifest-path", src + "/library/Cargo.toml"])
hb = find_hashbrown()[0]
if not os.path.exists(lib + "hashbrown"): shutil.copytree(hb, lib + "hashbrown")
p = "/src/control/group/generic.rs"; s = open(hb + p).read()
assert s.count('        target_arch = "wasm32",\n') == 1
i = s.index("cfg_if! {"); d = 0
for j in range(i, len(s)):
    d += {"{": 1, "}": -1}.get(s[j], 0)
    if s[j] == "}" and d == 0: break
open(lib + "hashbrown" + p, "w").write(s[:i] + "type GroupWord = u32;\ntype NonZeroGroupWord = core::num::NonZeroU32;\n" + s[j + 1:])
s = rd("Cargo.toml"); s = s.replace("[patch.crates-io]\n", "[patch.crates-io]\nhashbrown = { path = 'hashbrown' }\n")
if "hashbrown" not in s.split("exclude", 1)[-1].split("]", 1)[0]: s = s.replace("exclude = [", "exclude = [\n  \"hashbrown\",", 1)
wr("Cargo.toml", s)
s = rd("Cargo.lock"); s = re.sub(r'(name = "hashbrown"\nversion = "0.17.1"\n)source = "[^"]*"\nchecksum = "[^"]*"\n', r"\1", s); wr("Cargo.lock", s)
wr("std/src/hash/random.rs", rd("std/src/hash/random.rs"))  # unchanged: std promises HashDoS resistance and 64-bit hashes
# ---- SipHash: read bytes with shifts instead of through pointers to integers
p = "core/src/hash/sip.rs"; s = rd(p)
a = s.index("macro_rules! load_int_le"); i = s.index("{", a); d = 0
for j in range(i, len(s)):
    d += {"{": 1, "}": -1}.get(s[j], 0)
    if d == 0: break
s = s[:a] + "macro_rules! load_int_le { ($buf:expr, $i:expr, $int_ty:ident) => { u8to64_le($buf, $i, size_of::<$int_ty>()) as $int_ty }; }" + s[j + 1:]
s = set_body(s, "unsafe fn u8to64_le(buf: &[u8], start: usize, len: usize) -> u64", "let (mut lo, mut hi, mut i) = (0u32, 0u32, 0usize); while i < len { let b = unsafe { *buf.get_unchecked(start + i) } as u32; if i < 4 { lo |= b << (8 * i as u32) } else { hi |= b << (8 * (i as u32 - 4)) } i += 1; } ((hi as u64) << 32) | lo as u64")
wr(p, s)
# ---- collect without reusing the source Vec's buffer: in a JS array the old and new element types cannot share it.
# std does not promise the reuse, so the plain path (a new Vec, one push at a time) behaves the same.
p = "alloc/src/vec/in_place_collect.rs"; s = rd(p)
s = set_body(s, "default fn from_iter(iterator: I) -> Self", "let mut v = Vec::new(); for x in iterator { v.push(x) } v")
wr(p, s)
# ---- Environment variables (behaviour, not speed). std's fallback for this target defines `Env` as `Env(!)`, so rustc
# removes everything after `env::vars()`; and `getenv` is always None. Here they come from the JS host: `process.env`
# under Node, Bun and Deno, nothing in a browser. The three `limonite_env_*` functions are replaced by the backend (overlay.rs).
p = "std/src/sys/env/unsupported.rs"; s = rd(p)
assert "pub struct Env(!);" in s and "pub fn getenv(_: &OsStr) -> Option<OsString> {" in s, "std's env fallback changed"
wr(p, """use crate::ffi::{OsStr, OsString};
use crate::string::String;
use crate::vec::{self, Vec};
use crate::{fmt, io};

// replaced by the JS backend. All variables as "key\\0value\\0key\\0value..." (neither can contain a NUL)
#[inline(never)]
fn limonite_env_all() -> String { String::new() }
// replaced by the JS backend
#[inline(never)]
fn limonite_env_get(_key: &str) -> Option<String> { None }
// replaced by the JS backend. `None` removes the variable; false when there is no environment to change (a browser)
#[inline(never)]
fn limonite_env_set(_key: &str, _value: Option<&str>) -> bool { false }

pub struct Env {
    iter: vec::IntoIter<(OsString, OsString)>,
}

impl fmt::Debug for Env {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_list().entries(self.iter.as_slice()).finish()
    }
}

impl Iterator for Env {
    type Item = (OsString, OsString);
    fn next(&mut self) -> Option<(OsString, OsString)> {
        self.iter.next()
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        self.iter.size_hint()
    }
}

pub fn env() -> Env {
    let all = limonite_env_all();
    let mut parts = all.split('\\0');
    let mut v = Vec::new();
    while let (Some(k), Some(val)) = (parts.next(), parts.next()) {
        v.push((OsString::from(k), OsString::from(val)));
    }
    Env { iter: v.into_iter() }
}

pub fn getenv(key: &OsStr) -> Option<OsString> {
    limonite_env_get(key.to_str()?).map(OsString::from)
}

fn set(key: &OsStr, value: Option<&OsStr>) -> io::Result<()> {
    let Some(k) = key.to_str() else {
        return Err(io::const_error!(io::ErrorKind::InvalidInput, "environment variable names must be UTF-8 here"));
    };
    let v = match value {
        Some(v) => match v.to_str() {
            Some(v) => Some(v),
            None => return Err(io::const_error!(io::ErrorKind::InvalidInput, "environment variable values must be UTF-8 here")),
        },
        None => None,
    };
    if limonite_env_set(k, v) { Ok(()) } else { Err(io::const_error!(io::ErrorKind::Unsupported, "cannot change env vars on this platform")) }
}

pub unsafe fn setenv(key: &OsStr, value: &OsStr) -> io::Result<()> {
    set(key, Some(value))
}

pub unsafe fn unsetenv(key: &OsStr) -> io::Result<()> {
    set(key, None)
}
""")
# ---- SystemTime before 1970 (behaviour). std's fallback stores a SystemTime as an unsigned Duration since the epoch,
# so `UNIX_EPOCH - d` cannot exist; here it is signed seconds and nanoseconds, as on Unix and WASI. The clock is the
# backend's (`limonite_system_now`, overlay.rs).
p = "std/src/sys/time/unsupported.rs"; s = rd(p)
old_struct = "#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]\npub struct SystemTime(Duration);\n"
old_epoch = "pub const UNIX_EPOCH: SystemTime = SystemTime(Duration::from_secs(0));\n"
assert s.count(old_struct) == 1 and s.count(old_epoch) == 1 and s.count("impl SystemTime {") == 1, "std's time fallback changed"
s = s.replace(old_struct, """#[derive(Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
pub struct SystemTime {
    secs: i64,
    nanos: u32,
}

const NANOS: i128 = 1_000_000_000;

// replaced by the JS backend: the time since the Unix epoch
#[inline(never)]
fn limonite_system_now() -> Duration {
    Duration::ZERO
}
""").replace(old_epoch, "pub const UNIX_EPOCH: SystemTime = SystemTime { secs: 0, nanos: 0 };\n")
i = s.index("impl SystemTime {"); d = 0
for j in range(i, len(s)):
    d += {"{": 1, "}": -1}.get(s[j], 0)
    if s[j] == "}" and d == 0: break
s = s[:i] + """impl SystemTime {
    pub const MAX: SystemTime = SystemTime { secs: i64::MAX, nanos: 999_999_999 };

    pub const MIN: SystemTime = SystemTime { secs: i64::MIN, nanos: 0 };

    pub fn now() -> SystemTime {
        let d = limonite_system_now();
        SystemTime { secs: d.as_secs() as i64, nanos: d.subsec_nanos() }
    }

    fn total(&self) -> i128 {
        self.secs as i128 * NANOS + self.nanos as i128
    }

    fn from_total(n: i128) -> Option<SystemTime> {
        Some(SystemTime { secs: i64::try_from(n.div_euclid(NANOS)).ok()?, nanos: n.rem_euclid(NANOS) as u32 })
    }

    pub fn sub_time(&self, other: &SystemTime) -> Result<Duration, Duration> {
        let d = self.total() - other.total();
        let m = d.unsigned_abs();
        let dur = Duration::new((m / NANOS as u128) as u64, (m % NANOS as u128) as u32);
        if d >= 0 { Ok(dur) } else { Err(dur) }
    }

    pub fn checked_add_duration(&self, other: &Duration) -> Option<SystemTime> {
        Self::from_total(self.total().checked_add(i128::try_from(other.as_nanos()).ok()?)?)
    }

    pub fn checked_sub_duration(&self, other: &Duration) -> Option<SystemTime> {
        Self::from_total(self.total().checked_sub(i128::try_from(other.as_nanos()).ok()?)?)
    }
}""" + s[j + 1:]
wr(p, s)
# ---- Rc's reference counts, kept only where a program can see them (size and speed; compiler/src/rcfree.rs). Each
# place that changes a count asks `limonite_counted::<T>()`, which is `true` here and stays a call (overlay.rs). The JS
# backend answers it per `T`: false only when no code reads `T`'s counts and dropping `T` does nothing visible, so that
# the counts are never needed and JS's garbage collector frees the allocation. Natively, and with JS_KEEP_RC_COUNTS=1, it is
# always true and std behaves exactly as unpatched.
# UniqueRcUninit::new (make_mut of a shared Rc<[T]> or Rc<str>): its RcInner allocated through allocate_for_ptr_in,
# which is the same allocation, and which the backend makes for slices and str (shims.rs); allocate_for_layout with
# a closure making the pointer from raw memory would write the counts into bytes
UNIQUE_UNINIT = """        let ptr = unsafe {{
            {R}::allocate_for_layout(
                layout,
                |{l}| alloc.allocate({l}),
                |mem| mem.with_metadata_of(ptr::from_ref(for_value) as *const {I}<T>),
            )
        }};"""
UNIQUE_UNINIT_NEW = """        // limonite: the same allocation, through allocate_for_ptr_in for an unsized value (a slice, str); a sized one
        // as std makes it
        let ptr = if size_of::<*const T>() != size_of::<*const ()>() {{
            (unsafe {{ {R}::allocate_for_ptr_in(ptr::from_ref(for_value), &alloc) }}) as *mut {I}<T>
        }} else {{ unsafe {{
            {R}::allocate_for_layout(
                layout,
                |l| alloc.allocate(l),
                |mem| mem.with_metadata_of(ptr::from_ref(for_value) as *const {I}<T>),
            )
        }} }};"""
p = "alloc/src/rcs/rc.rs"; s = rd(p)
def sub1(s, old, new):
    assert s.count(old) == 1, old
    return s.replace(old, new)
s = sub1(s, "\ntrait RcInnerPtr {", "\n/// limonite: whether `Rc<T>`'s and `Weak<T>`'s reference counts are kept (see patch-std.py)\n#[inline(never)]\nfn limonite_counted<T: ?Sized>() -> bool {\n    true\n}\n\ntrait RcInnerPtr {")
# Rc::drop and Weak::drop: nothing to do when the counts are not kept
s = sub1(s, """    fn drop(&mut self) {
        // ignore-tidy-undocumented-unsafe
        unsafe {
            self.inner().dec_strong();""", """    fn drop(&mut self) {
        if !limonite_counted::<T>() {
            return;
        }
        // ignore-tidy-undocumented-unsafe
        unsafe {
            self.inner().dec_strong();""")
s = sub1(s, """    fn drop(&mut self) {
        let inner = if let Some(inner) = self.inner() { inner } else { return };

        inner.dec_weak();""", """    fn drop(&mut self) {
        if !limonite_counted::<T>() {
            return;
        }
        let inner = if let Some(inner) = self.inner() { inner } else { return };

        inner.dec_weak();""")
# Rc::clone, Rc::downgrade and Weak::clone: the increments
s = sub1(s, """        unsafe {
            self.inner().inc_strong();
            Self::from_inner_in(self.ptr, self.alloc.clone())""", """        unsafe {
            if limonite_counted::<T>() {
                self.inner().inc_strong();
            }
            Self::from_inner_in(self.ptr, self.alloc.clone())""")
s = sub1(s, """        this.inner().inc_weak();
        // Make sure we do not create a dangling Weak""", """        if limonite_counted::<T>() {
            this.inner().inc_weak();
        }
        // Make sure we do not create a dangling Weak""")
s = sub1(s, """    fn clone(&self) -> Weak<T, A> {
        if let Some(inner) = self.inner() {
            inner.inc_weak()
        }""", """    fn clone(&self) -> Weak<T, A> {
        if limonite_counted::<T>() {
            if let Some(inner) = self.inner() {
                inner.inc_weak()
            }
        }""")
s = sub1(s, UNIQUE_UNINIT.format(R="Rc", I="RcInner", l="layout_for_rc_inner"), UNIQUE_UNINIT_NEW.format(R="Rc", I="RcInner"))
wr(p, s)
# (Arc's: the same)
p = "alloc/src/rcs/arc.rs"; s = rd(p)
s = sub1(s, UNIQUE_UNINIT.format(R="Arc", I="ArcInner", l="layout_for_arcinner"), UNIQUE_UNINIT_NEW.format(R="Arc", I="ArcInner"))
wr(p, s)
# ---- thread-locals: this target has no threads (std's no_threads storage), so a thread-local is never destroyed and
# its pointer is never null. `with` and `initialize_with` skip the "during or after destruction" check, which was a
# panic at every use (size).
p = "std/src/thread/local.rs"; s = rd(p)
s = sub1(s, """        match self.try_with(f) {
            Ok(r) => r,
            Err(err) => panic_access_error(err),
        }""", """        // limonite: never null here (no threads: never destroyed)
        unsafe { f(&*(self.inner)(None)) }""")
s = sub1(s, """        let thread_local = unsafe { (self.inner)(None).as_ref().ok_or(AccessError)? };
        Ok(f(thread_local))""", """        // limonite: never null here (no threads: never destroyed)
        Ok(f(unsafe { &*(self.inner)(None) }))""")
s = sub1(s, """            match (self.inner)(Some(&mut init)).as_ref() {
                Some(r) => r,
                None => panic_access_error(AccessError),
            }""", """            // limonite: never null here (no threads: never destroyed)
            &*(self.inner)(Some(&mut init))""")
wr(p, s)
# ---- TypeId's hash: the upper 64 bits of its u128 (as `Debug` builds it from the words' addresses), not a u64 read
# through a pointer cast of its words, which are address objects in JS with no bytes to read. The same value on
# little-endian wasm32.
p = "core/src/any.rs"; s = rd(p)
old = "unsafe { crate::ptr::read_unaligned(self.data.as_ptr().cast::<u64>().offset(1)) };"
assert old in s, "TypeId hash"
s = s.replace(old, "(self.as_u128() >> 64) as u64; // limonite: from the words' addresses", 1)
# and `as_u128` itself from the words' addresses with shifts (the bytes of an address, `to_ne_bytes`, are a transmute
# of a pointer into an array, which an address object can't give); the same value on little-endian wasm32
old = """        let mut bytes = [0; 16];

        // This is a provenance-stripping memcpy.
        for (i, chunk) in self.data.iter().copied().enumerate() {
            let chunk = chunk.addr().to_ne_bytes();
            let start = i * chunk.len();
            bytes[start..(start + chunk.len())].copy_from_slice(&chunk);
        }
        u128::from_ne_bytes(bytes)"""
assert old in s, "TypeId as_u128"
s = s.replace(old, """        // limonite: each word's address, least significant word first (as from_ne_bytes reads them on little-endian)
        let mut r = 0u128;
        for (i, chunk) in self.data.iter().copied().enumerate() {
            r |= (chunk.addr() as u128) << (i as u32 * usize::BITS);
        }
        r""", 1)
wr(p, s)
# Option::as_slice / as_mut_slice: std makes the slice by adding offset_of!(Self, Some.0) bytes to a pointer to the
# Option, which has no bytes here; the same slices, from the payload's reference (an empty slice for None)
p = "core/src/option.rs"; s = rd(p)
s = set_body(s, "pub const fn as_slice(&self) -> &[T]", "match self { Some(x) => crate::slice::from_ref(x), None => &[] }")
s = set_body(s, "pub const fn as_mut_slice(&mut self) -> &mut [T]", "match self { Some(x) => crate::slice::from_mut(x), None => &mut [] }")
wr(p, s)
# FilterMap::next_chunk copies the Option's payload by its offset (offset_of!(Option<B>, Some.0)) whether it is
# there or not; the same, for every value that can be there, written only when it is
p = "core/src/iter/adapters/filter_map.rs"; s = rd(p)
old = """            unsafe {
                let opt_payload_at: *const MaybeUninit<B> =
                    (&raw const val).byte_add(core::mem::offset_of!(Option<B>, Some.0)).cast();
                let dst = guard.array.as_mut_ptr().add(idx);
                crate::ptr::copy_nonoverlapping(opt_payload_at, dst, 1);
                crate::mem::forget(val);
            };"""
assert old in s, "FilterMap::next_chunk"
s = s.replace(old, """            // limonite: the payload written where it is, by value
            if let Some(v) = val { unsafe { guard.array.get_unchecked_mut(idx).write(v); } }""", 1)
wr(p, s)
