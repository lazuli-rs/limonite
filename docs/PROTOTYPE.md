# Prototype

A rustc backend that compiles unmodified Rust, including the real `core`, `alloc` and `std`, to readable ES modules.
About 4,300 lines of Rust in [compiler](compiler/src) and 400 lines of JS in [runtime/rt.js](runtime/rt.js).

```
./build-sysroot.sh                 # build std for the backend (about 6 s)
node harness/run.mjs [filter]      # compare LLVM, this backend, and handwritten JS
node harness/selfcheck.mjs         # the harness must reject 11 kinds of failure
node harness/aliasing.mjs          # the 20 aliasing programs from DESIGN 3.1
ESBUILD=<path to esbuild> node harness/bench.mjs
```

Read `programs/X.rs` (Rust), `programs/X.js` (handwritten) and `output/X.js` (generated) side by side.

## Results (2026-11-25)

* (first session) **25 of 25** programs match LLVM `wasm32-wasip1` on output, exit code and panic message: 12 programs, 7 panic or exit
  programs, 6 larger tests. Without the std patches (`patch-std.py`) it is 23 of 25, and both failures throw "not supported".
* Aliasing (DESIGN 3.1): of 14 legal cases, 11 pass and 3 refuse (container_of through bytes, retyping a `Vec`, copying a struct
  as bytes). Of 3 cases legal only under Tree Borrows, 1 passes and 2 refuse. None is silently wrong.
* Speed against handwritten JS, Node 22, whole process minus startup, best of 3: 0.9x to 1.7x for seven compute programs, 3.5x for string-heavy code, **36x for a `HashMap` program**.
* Size against handwritten JS (minified, brotli, runtime included): 3x to 9x for nine programs, 20x to 22x for `calc` and `shared`, 100x
  for the `HashMap` one (95 KB minified). All 12 are smaller than the same program as LLVM WASI wasm (`-O`, stripped). See `output/bench.txt`.

## The Solid card (2026-11-25, second session)

[examples/card.rs](examples/card.rs) is the card from [evidence/size](evidence/size), written in Rust with a JSX-like `view!` macro
([crates/solid.rs](crates/solid.rs), [crates/solid_macro.rs](crates/solid_macro.rs)). [output/card.js](output/card.js) is what it compiles to.
JS functions are imported with `#[link_name = "js:module#name"]`; the forms are listed in [imports.rs](compiler/src/imports.rs).

| | Rust | Solid JSX | limit |
|---|---|---|---|
| per card, minified | 694 bytes | 673 bytes (1.03x) | 2x |
| 1 card, brotli | 13,717 | 12,638 (+1,079) | +5 KB |
| 50 cards, brotli | 15,098 | 14,009 | |

A bug found afterwards and fixed: two `update` calls in one handler lost one, because Solid 2 hides a write until it flushes. `update`
now passes a function, as Solid code does. `get` right after `set` still returns the old value; that is Solid 2's behavior.

Both bundled by the same Vite. `node web/behavior.mjs` clicks and types in headless Chrome and compares every step: 13 steps for
1 card and 26 for 50 cards, identical. The cards are near copies, so brotli per card is optimistic for both sides. The card uses
no formatting or collections beyond one `Vec`; `format!` with padding, sorting or `HashMap` would add the sizes above.

Not done: checking the types of values that come from JS, props and refs in `view!`, hot reload, TypeScript definitions,
Cargo. `String` signals are bytes, so text typed by the user is encoded and decoded once each way.

## 64-bit integers and strings (2026-11-25, third session)

* **64-bit** ([pairs.rs](compiler/src/pairs.rs)): functions that mix bits work on two 32-bit numbers; elsewhere a `u64` stays a BigInt. The two
  meet through a shared 8-byte buffer (4 to 8 ns, [evidence/int64](evidence/int64)). Not lowered: 128-bit, shifts by a variable amount, division.
* **Strings**: `Text` in [rt.js](runtime/rt.js) is the two-form object from DESIGN 3.8, as a subclass of `Vec`. Any access that could change
  bytes makes it a plain byte vector for good, so no cached text can go stale. [tests/forms.rs](tests/forms.rs) switches forms with
  pointers live; `harness/mutate_text.py` breaks the object ten ways and the test notices all ten.
* **HashMap**: std is patched to use 32-bit groups in `hashbrown` (internal). An earlier patch also replaced `RandomState`'s hash with a 32-bit
  one; it is **reverted**, because std documents HashDoS resistance and other code uses these hashes as 64-bit random seeds.
* An audit against std's documentation found and fixed: `String::with_capacity(n).capacity()` below `n`, and 32-bit hashes. Comparing addresses of
  references to plain values gave a wrong answer; it now throws. Left: `format_args!("literal").as_str()` gives `None`.

| Node 22, whole process minus startup | before | after | handwritten JS |
|---|---|---|---|
| `words` (HashMap, text), with real SipHash | 575 ms | 126 ms | 16 ms |
| `cart` (objects, text; ten times longer than before) | | 189 ms | 82 ms (LLVM wasm: 298 ms) |
| `mix64` (xorshift, FNV-1a) | | 58 ms | 239 ms, with BigInt |
| one SipHash 1-3 of a `u64` | about 5,300 ns | about 220 ns | |

**What the `HashMap` program's 25 KB is** ([evidence/stdsize](evidence/stdsize), brotli; parts overlap, so they do not add up): removing the non-ASCII
path of `to_lowercase` saves 5.2 KB, the message for slicing a string badly 3.2 KB, sorting 2.9 KB. `HashMap` alone in a small program
costs about 7 KB, including SipHash (measured before the hash was restored; 8.2 KB for the whole program after).

The harness had a hole: a test that panicked in both LLVM and here counted as agreeing. Tests outside `panics/` must now exit with 0. That
exposed a wrong column in panic locations, now fixed. 28 of 28 agree. The run without std patches has not been repeated. Nothing here has
been run in Safari's engine; only the 64-bit microbenchmarks were.

## Cargo (2026-11-25, fourth session)

`bin/limonite.mjs build|run|size` runs Cargo with this backend for `wasm32-unknown-unknown` and writes `target/js/<bin>.js` with `rt.js`.
A hash of the backend and runtime goes into the rustc flags, so Cargo rebuilds when either changes. `limonite size` prints what
each crate contributes to the output. Data tables are listed on their own line as "(constants)": in `url` they are the
IDNA and ICU tables, 42% of the code before minifying.

[survey/](survey/) builds one small program for each of 51 popular crates, with LLVM (`wasm32-wasip1`) and with this backend,
and compares their output. **All 51 match** at a pointer or aggregate
form. Sizes are brotli. The JS is minified with `rt.js` by esbuild. The wasm
has its custom sections stripped but is not run through wasm-opt. All but two are smaller as JS than as wasm (sha2: 26 KB against 22 KB; serde_json 70 against 67):
the median ratio is 0.74, from 8 KB vs 18 KB (`bitflags`) to 90 KB vs 92 KB (`pulldown_cmark`). The wasm builds carry WASI's
std, and the JS prints with `console`, so the small programs mostly measure that fixed cost.

Pointer arithmetic now covers addresses with no allocation behind them, tagged pointers (`map_addr`), pointers into one
buffer reached through casts to different element types, and the bytes of plain `#[repr(C)]` structs. A byte pointer to a
struct reads the struct's current fields and writes back into them. Through a `*const` it can hand out copies of its bytes
as arrays and slices; through a `*mut` it refuses, because writes to a copy would be lost
([tests/ptrmath.rs](tests/ptrmath.rs), [tests/structbytes.rs](tests/structbytes.rs)). `examples/app` (semver, anyhow,
thiserror, itoa, smallvec) now gives the same output and exit code as LLVM. Closures are tested in
[tests/closures.rs](tests/closures.rs). generic-array (under sha2 and the RustCrypto crates) builds `GenericArray<T, N>` as
a tree of structs but uses it only as `[T; N]`; for numbers it is now that typed array, and its fields are views onto it. async is designed in [ASYNC.md](ASYNC.md) but not built.

Bugs this found that would have been silent:
* `Arc<[T]>` and `Rc<str>` started with counts of 0.
* Writing raw memory as a struct set properties on the pointer object. It now throws.
* Arithmetic on bare addresses counted bytes instead of elements: `dangling::<u32>().add(3)` was address 7, not 16.
* `ptr::eq` was false for two pointers to the same bytes made through different casts.
* `Arc::from(Box<dyn T>)` first stored the box's cell instead of its value, and printed `NaN` (caught by
  [tests/coercions.rs](tests/coercions.rs) before it shipped).
* Copying bytes out of a buffer that had once been seen through an unaligned cast read empty object slots, so
  serde_json printed `1.5` as three zero bytes. The fix separates raw memory that may hold objects (from `$alloc`)
  from typed arrays merely viewed as bytes ([tests/bytecopy.rs](tests/bytecopy.rs)).
* A whole-value write through `&mut` to another crate's one-field wrapper (`*self = ...` inside num-bigint's `BigUint`)
  rebound the local variable instead of writing through the pointer; 13! lost its second digit
  ([tests/enumswap.rs](tests/enumswap.rs)).
* `usize as *const T` (exposed provenance) gave a bare address, so bytes' tagged buffer pointers could not be related
  back to their buffer. Addresses now map back to the value placed there.
* Every address taken stayed taken, so a long test run (hashbrown's) exhausted the 32-bit address space and every
  later test failed. `dealloc` now gives the range back, and an allocation that cannot be had returns null, Rust's
  allocation failure, as it would in wasm32's 4 GB.
* std's in-place `collect` reuses the source `Vec`'s buffer for a new element type, which a JS array cannot do; the
  patched std collects into a new `Vec` (std does not promise the reuse).
* `panic!("literal")` in editions 2015/2018 goes through std's `begin_panic`, which ran std's whole panic machinery and
  aborted; it is now a panic like any other.
* The optimizer's liveness analysis was quadratic (a flag per variable per block, swept until stable). One of
  num-bigint's test files took over 15 minutes to build; with bitsets and a worklist it builds in seconds.
* Ordering two pointers (`a < b`) required them to be in one allocation; std's `thread::current()` compares a pointer
  with a sentinel address.
* std's `memrchr` read its aligned middle part as object slots that were never written (`align_to::<(usize, usize)>`).
  It now decodes each pair from the bytes.
* Comparing an array of bools or `u128`s with a slice (`[T; N] == [T]`, and `try_from` a slice) compared against the
  slice's first element, because the cast to `&[T; N]` handled only typed arrays; rand's `value_stability` tests found it
  ([tests/arrcast.rs](tests/arrcast.rs)). `[bool; 2]` read as a `u16` (a MIR optimization of that comparison) read garbage.
* Iterating over zero-sized elements counted to a synthetic address: `[(); 3].iter().count()` was 65584, and
  `.cloned().count()` never finished. std keeps the remaining count in the iterator's end pointer for zero-sized types
  ([tests/zst.rs](tests/zst.rs)).
* Text written with `std::io::stdout()` (not `println!`) disappeared: std's stdout on this target accepts bytes and
  drops them. It now goes to the console, and std's own cleanup flushes it at exit
  ([tests/sysalloc.rs](tests/sysalloc.rs)). std's start-up (`rt::init`, which names the main thread) and cleanup
  (`rt::cleanup`) run around `main` only when the program uses what they set up, so a UI bundle pays nothing for them.
* `collect::<Result<Vec<_>, _>>()` returned the last error instead of the first: an optimizer pass treated any
  variable or field as never `null`, so it dropped the test of a nested `ControlFlow` whose empty variant is null
  ([tests/collectresult.rs](tests/collectresult.rs)). The same assumption could misfire on any `Option` held in a variable.
* A `HashMap` whose key is a byte (`HashMap<u8, _>`) failed: the cast from hashbrown's control bytes to its bucket type
  `(u8, V)` was taken for "a pointer to a first field, back to its struct" ([tests/bytemaps.rs](tests/bytemaps.rs)).
* A slice made from a pointer form `$slice` did not know held the pointer itself as its only element, whatever its length.
  `bytes_of(&struct)` printed zeros. It now throws.

## Crates' own test suites (2026-11-25)

`limonite test` builds a crate's unit and integration test binaries with this backend and runs each under node. libtest's
entry point is replaced by a runner in `rt.js` that prints libtest's format and handles `#[should_panic(expected)]`,
`#[ignore]`, tests returning `Result`, name filters and the exit code. A test that stops on something the backend does not
support is reported as that, separately from failures; a panic that reaches `catch_unwind` is one (we build with
`panic=abort`).

[survey/suites.mjs](survey/suites.mjs) runs each survey crate's own tests natively (LLVM, host) and as JS, and compares
every test's outcome by name. **5,613 of 5,812 tests (96.6%) have the same outcome, over 40 crates** (earlier runs:
4,106 of 4,502 over 30, then 5,381, 5,487, 5,488, 5,510 and 5,530 of 5,732 over 39). All tests agree in bitflags, csv, either, fnv, heck, itoa, miniz_oxide,
percent-encoding, quick-xml, rustc-hash, ryu, semver, sha2, strsim, thiserror, tinyvec and unicode-width; most do in
pulldown-cmark (1,257 of 1,262), bytes (1,063 of 1,080), itertools (407 of 409), hashbrown (110 of 115), petgraph
(335 of 346), indexmap (175 of 183), serde_json (142 of 144) and chrono (250 of 290). Most of what is left needs
unwinding, threads, a filesystem or network, wasm-bindgen (chrono's `Utc::now()`), or is a trybuild compile-error test.

The differences, by cause: pointer differences between pointer forms not yet related (41 tests), BigInt mixed with numbers
in u64-to-float conversion (20), chrono reaching wasm-bindgen imports for `Utc::now()` (16), `abort` (14), `$container`
not finding a field's struct (11), smaller gaps (~25). Expected and not bugs: 14 need unwinding (`catch_unwind`), 6 read
files from disk, 2 use Rust async. 13 crates do not build as JS because their dev-dependencies (getrandom through
rand/proptest/quickcheck, or rayon) refuse `wasm32-unknown-unknown`; 7 do not run natively with this nightly.

## Speed of crates' tests (2026-11-26)

Each test binary timed on its own, natively (cargo's default test build: unoptimized) and as JS (`-Copt-level=3`), one
test thread, from the binaries a suite run leaves behind:

| test binary | JS before | JS now | native | now / native |
|---|---|---|---|---|
| hashbrown lib | 42.6 s | 3.35 s | 1.51 s | 2.2x |
| sha2 `mod` | 25.4 s | 2.26 s | 0.74 s | 3.1x |
| itertools `test_std` (rand_chacha via ppv-lite86) | 20.4 s | 6.3 s | 0.46 s | 14x |
| indexmap `quick` | 4.1 s | 1.9 s | 0.49 s | 3.8x |
| ryu `d2s` | 12.0 s | 4.2 s | 1.55 s | 2.7x |
| ryu `f2s` | 7.4 s | 2.5 s | 1.16 s | 2.2x |
| num-bigint `modpow` | 11.5 s | 3.0 s | 0.92 s | 3.3x |

What it took, all general:
* **Functions too large for V8.** V8 does not optimize a function over 60 KB of bytecode. SHA-512's 80 unrolled rounds
  were one 200 KB function running in the interpreter. [split.rs](compiler/src/split.rs) moves long straight-line runs
  of a function that is too large into functions of their own.
* **Small arrays as variables.** `[u64; 2]` locals that are only indexed by constants become a variable per element
  (`scalarize_arrays` in [js.rs](compiler/src/js.rs)), so the 64-bit pair lowering keeps them as 32-bit halves; copies
  `t = x.slice()` that are only read while `x` is unchanged are dropped (`array_copies`). In SHA-512 that removed 958
  BigInt crossings, 124 `BigUint64Array.of` and 400 copies per block.
* **Bytes and numbers.** `u64::from_be_bytes(chunk.try_into())`, `buf[..].copy_from_slice(&x.to_le_bytes())`, an 8-byte
  group load and `u64::from_ne_bytes([b; 8])` are one read or write each (`$readAt`, `$writeAt`, `$load64`, `$splat64`),
  and the pair lowering turns the 64-bit ones into two 32-bit loads. Byte swap, popcount, leading and trailing zeros are
  constant-time (they were loops over bits or bytes, in BigInt for 64 bits).
* **Views onto fresh buffers.** Creating a typed-array view onto the buffer of a just-allocated small array costs V8 about
  500 ns, ten times the copy. Unions, `transmute` between small arrays and union field reads now copy through an 8-byte
  scratch buffer (floats still go through a view, to keep a NaN's payload).
* **Inlining.** A one-expression function was not inlined when rewrites had left unreachable blocks behind.

* **Array access through pointers.** `*p.add(i)` made a pointer object for every access; now `$at`/`$setAt`, written out at
  each site as `p instanceof Elem ? p.b[p.o + i] : ...` so that each site's keyed access sees one kind of array (one shared
  helper sees them all, and V8 makes it slow). num-bigint's `modpow` did 437 million of these.

* **128-bit arithmetic on four 32-bit limbs.** In a function the 64-bit lowering handles, a u128 expression that ends cut
  to 64 bits (ryu's `mul_shift_64`: a 64x64 product, `>> 64`, a sum, a variable shift) is computed on four limbs, with
  `$mul64q`, `$mulq` and `$shrq` for products and variable shifts ([tests/wide128.rs](tests/wide128.rs)).
* **Small copies.** `$copy` looked up both buffers to see whether raw memory there held objects; until any raw memory
  holds one, it no longer looks, and a few integers copy in a loop (ryu's two-digit writes).

Still slow: rand's ChaCha (via ppv-lite86) turns each `[u32; 4]` lane into a u128 through a union for every XOR and back;
that is lane-wise XOR, but seeing it needs reasoning across statements and through the union. Code like this can still be several times slower than native; where it matters, a browser API
(`crypto.subtle`, `CompressionStream`) can be put behind a `[patch]` drop-in.

Found on the way: `std::mem::swap` on two arrays did nothing (it set a property on the array object); the 64-bit pair
lowering took `(y << 64) | x` for a u64 because `x` is one, and dropped the high half of the u128 (rand's `value_stability`
tests, once inlining put `next_u64` into the same function; uuid's `u64_pair_roundtrip` passes since). After all of this
the full suite run gives **5,488 of 5,732**; it took 13 minutes. Over the 51
survey crates the median JS/wasm ratio is 0.74 (0.73 when last recorded): sha2 shrank to 26 KB (was 30), pulldown-cmark grew
to 90 KB (86) and serde_json to 70 KB, now more than its 67 KB wasm; per-crate sizes were not kept in between, so which
change grew them is not known. The `$D` descriptor table was built
with object spreads, which bundlers must keep; with its pointer entry that kept the whole address space in every program
(fizzbuzz 1,660 bytes brotli, now 508; 701 in the first session). The other bench programs are still about 900 bytes
larger than in the first session (cart 3,071 → 3,974): `Vec::retain`'s one-element `copy_nonoverlapping` now goes through
the raw-memory-aware `$copy`. `words` takes 128 ms against 91 then (120 at the start of this session). Current numbers:
[output/bench.txt](output/bench.txt); survey sizes, kept from now on for comparison: [survey/sizes.txt](survey/sizes.txt).

## Emulation gaps (2026-11-26)

From 5,488 to 5,510 crate tests: bytes 1,063 → 1,075, indexmap 175 → 180, slab 37 → 42. What was wrong, all silent:
* **Calls through a constant vtable were deleted.** The optimizer took `CONST7.drop(..)` for an enum constructor
  (`Result.Ok(..)`, which has no effects) once an object's fields became variables; a `drop` vanished
  ([tests/vtconst.rs](tests/vtconst.rs)).
* **`Vec` capacities and `try_reserve`.** Growth now follows `RawVec`: at least double, a minimum by element size (8 for
  bytes, 4 up to 1 KiB, else 1), `reserve_exact` exact; `try_reserve` was compiled from std's body against our `Vec` and
  returned `Ok` without growing; `reserve(usize::MAX)` reported capacity 10 instead of panicking "capacity overflow"
  ([tests/vecgrow.rs](tests/vecgrow.rs), [programs/panics/capoverflow.rs](programs/panics/capoverflow.rs)). A `Vec` over a
  plain array keeps its capacity in a field, so the array stays packed (letting it have holes cost cart 16%; the field
  costs about 4%). `String`s still held as JS text grow their capacity the same way.
* **Pointer equality** compares addresses across objects, and gives the other side an address when one has one (a freed
  range can be given again, as natively). An empty slice made from a bare address keeps that address.
* **A `#[repr(C)]` struct's pointer cast to its first field** (bytes' reference-count header): classes used through raw
  pointers say which number is at offset 0.
* **The address of a `&u8`** (a reference kept as its value) cast to a raw pointer: the pointer is kept beside the value
  when the reference is made by `&place` in the same function ([tests/addrref.rs](tests/addrref.rs)). A reference returned
  by a function (`Vec`'s `Index`) still has no address; that would need the representation of such references to change
  (4 tests in all).

Cost: most survey crates about 1 KB larger, bench programs 250 to 300 bytes brotli, cart about 4% slower.

Then to 5,530 (num-bigint 158 → 166, petgraph 335 → 340, arrayvec 46 → 49, smallvec 55 → 57, minijinja 25 → 27),
again mostly silent errors:
* **Calls to any function named `BigInt…` or `Number…` were taken for JS's own `BigInt(..)` and `Number(..)`**, which
  have no effects; num-bigint's type is called `BigInt`, so `a ^= b` and friends vanished when their result was unused
  ([tests/jsnames.rs](tests/jsnames.rs)). Rust types named like JS classes (`Obj`, `Text`, `Map`, `Promise`, ..) are
  renamed in the output, so they cannot shadow the runtime's or JS's own.
* **Copies of Copy values kept as objects were shared**: `v.clone()` of a `Vec<[u64; 3]>` or of `Copy` structs gave both
  vectors the same element objects, so changing one changed the other. A copy of a Copy type now duplicates each
  element; a copy of anything else is a move, so sharing stays ([tests/vecarrs.rs](tests/vecarrs.rs)).
* **u64 and i64 to f32 rounded twice** (to f64, then f32); now once, by rounding to odd at 53 bits first
  ([tests/intfloat.rs](tests/intfloat.rs)).
* **Owning pointers stored in raw memory** (an `Rc` in SmallVec's heap buffer) came back as bare addresses; a pointer
  written into bytes keeps its object beside the bytes ([tests/rawowned.rs](tests/rawowned.rs)).
* **Whole arrays through pointers** (`copy_to_nonoverlapping(&[u8; N], dst, 1)`, `write_bytes` of an array, writing an
  array into a vector's spare capacity) were dropped or failed ([tests/wholearr.rs](tests/wholearr.rs)).
* **A `&T` iterator over `MaybeUninit<T>`** handed out values where the closure expected pointers; **a pointer to a
  `MaybeUninit` field** of a static (`OnceLock`) was the field's contents, `undefined`
  ([tests/oncelock.rs](tests/oncelock.rs)).
* **`Arc::into_raw(..) as *const ()` and back** lost the way to the counts ([tests/arcraw.rs](tests/arcraw.rs)).
* **Enums kept as null-or-payload transmuted to their bytes** (`ControlFlow<bool>` to `u8`, `Option<char>` to `u32`)
  now use rustc's niche value for the dataless variant ([tests/nichebytes.rs](tests/nichebytes.rs)).

**Test suites that could not build** now do, through drop-in replacements that `limonite` patches in
([crates/README.md](crates/README.md)): getrandom 0.2 (memchr, ropey, winnow and others reach it through rand,
proptest or quickcheck), wait-timeout and rusty-fork (proptest). memchr's suite then hung in one test: a 256-entry
`const` table rebuilt on every call (constant number tables of 16 or more are now made once, as `LITn`) and an
address taken for every new buffer only to check its alignment (the low bits of an address now come from the
pointer's offset, since every placed object starts at a multiple of 16; and objects are only made findable by
address, which costs a WeakRef each, in programs that use exposed provenance). Tests of the host CPU's own code paths
(memchr's NEON) are left out of the comparison. memchr: 83 of 83, the 40th crate. Survey: all 51 still match LLVM,
median size ratio 0.75 (several crates about 1 KB larger than at the start of this work); bench programs 120 to 280
bytes brotli larger, speeds unchanged.

Found on the way and fixed: the first version of the table rule rewrote `LITn.slice()[i]` to `LITn[i]` also where the
element is a place (`&LITn.slice()[i]`, written through), so several of itoa's buffers made from one uninitialized
constant shared their bytes; the rule now runs only on reads, as its own pass ([tests/sharedbufs.rs](tests/sharedbufs.rs)).

Since then, drop-ins for wasm-bindgen, wasm-bindgen-test, js-sys and os_pipe let ropey, url, smol_str and
unicode-segmentation build; fixedbitset still fails (its suite lacks a dev-dependency) and winnow reaches snapbox,
which is Unix and Windows only.

**Then to 6,120 of 6,274 (97.5%) over 43 crates** (ropey 349 → 377, smol_str 20 → 26, unicode-segmentation 21 → 23,
url 65, chrono 268). What was wrong:
* **A slice of raw memory was a copy.** `slice::from_raw_parts_mut` over a SmallVec's heap buffer gave a fresh array, so
  `&mut v[i]` wrote into the copy. It is now a view: a typed array on the same bytes for numbers, an array whose
  elements are the memory's slots for anything else, with the memory's addresses.
* **`Arc::make_mut` of a shared value** writes a new `ArcInner` field by field into fresh memory, then the value at
  `ptr.byte_add(data_offset)`. Casts to a struct pointer now carry its class (fresh memory starts as a blank one), and
  classes whose pointers are moved by bytes know their fields' offsets, so the moved pointer is the field
  ([tests/arcmakemut.rs](tests/arcmakemut.rs)).
* **A constant union whose live field is not the first** (`LazyLock` before it runs holds its `fn`, not its value) could
  not be compiled; this stopped every proptest suite.
* **`Instant::now()` and `SystemTime::now()`** panicked, as std has no clock on this target; they now read
  the time origin plus `performance.now()` ([tests/clocks.rs](tests/clocks.rs)). proptest's timeouts use `Instant`.
* **A `Display` returning `Err` was ignored**: `write!` returned `Ok`. It now returns the `Err`, and `format!` panics as
  std does ([tests/fmterr.rs](tests/fmterr.rs), [programs/panics/fmtpanic.rs](programs/panics/fmtpanic.rs)). Unlike
  native, the text before the failure is not written, since the arguments are formatted whole before the write.

**Then to 6,159 of 6,274 (98.2%)** (ropey 408, petgraph 342, minijinja 28, hashbrown 110, chrono 269, itertools 408,
rand 88, ordered-float 71). Two of std's platform fallbacks are now patched, in [patch-std.py](patch-std.py), because
they can genuinely work in JS; these are the first std patches that change behaviour, not only speed:
* **Environment variables**: `env::vars`, `var` and `set_var` read and change `process.env` under Node, Bun and Deno.
  A browser has no environment: the list is empty and `set_var` returns std's `Unsupported` error. std's fallback
  defines `Env` around `!`, so before this every `env::vars()` took the rest of the function with it (ropey's 32
  proptests stopped there, inside proptest's start-up) ([tests/envvars.rs](tests/envvars.rs)).
* **`SystemTime` before 1970**: signed seconds and nanoseconds, as on Unix and WASI; std's fallback was an unsigned
  `Duration` ([tests/pre1970.rs](tests/pre1970.rs)).

Threads are deliberately not emulated: the fallback's `spawn` fails at once, as it should on the web. The rule for
the platform layer: emulate only what genuinely works in JS, and make everything else fail fast and clearly.

Bugs fixed on the way, each silent or a crash:
* **`swap_with_slice`** (std's `ptr::swap_nonoverlapping`) swapped elements as raw bytes, which elements held as
  objects do not have ([tests/swapslices.rs](tests/swapslices.rs)).
* **`Vec::resize` with a `Copy` struct** put one object in every slot (petgraph's Tarjan SCC)
  ([tests/copyresize.rs](tests/copyresize.rs)).
* **A raw-memory cast named a class that was never emitted** (a tuple's, then the `(T, ())` buckets of a `HashSet`)
  ([tests/tuplemap.rs](tests/tuplemap.rs)).
* **`Arc::into_raw` of a zero-sized value** (a closure without captures, behind minijinja's `DynObject`) lost the way
  to the counts ([tests/zstarc.rs](tests/zstarc.rs)).
* **`x + 0.0` was folded to `x`** for floats, which is wrong for -0.0; ordered-float canonicalizes with it
  ([tests/negzero.rs](tests/negzero.rs)).
* **Arrays of arrays**: zero-sized ones were built two ways, `raw_eq` compared nested arrays by identity, and
  transmuting `[[u32; 2]; 2]` to `u128` crashed ([tests/emptyarrs.rs](tests/emptyarrs.rs)).
* **Iterating a `Vec<()>`** was unsupported ([tests/unitvec.rs](tests/unitvec.rs)).
* A custom `#[global_allocator]` is never called in the JS output; a program that defines one now gets a warning
  saying so. The wasm-bindgen-test drop-in fails async tests with a clear error instead of reporting them ignored.
  `LIMONITE_STACK=n` prints longer stacks for JS errors in test output.

Cost: about 300 to 500 bytes brotli per program (the raw-memory slice view, the formatting-error message, field
offsets); median JS/wasm size ratio 0.75 → 0.77. Survey: 51 of 51 still match.

Left, each with its reason:
* **Unwinding** (`catch_unwind`, quickcheck's runner): about 40 tests. Production and tests stay `panic = "abort"`; the
  plan is to rewrite those tests so they run under abort ([TEST-CORPUS.md](TEST-CORPUS.md)).
* **Threads** (by decision), files, sockets, the host CPU's own paths, `#[cfg(debug_assertions)]` tests (the
  comparison build is release), rand 0.5's entropy (no web backend without wasm-bindgen's extern blocks).
* **Rust `async`** ([ASYNC.md](ASYNC.md) stage 2): the compiler side is now built (coroutines, and loops that an await
  enters in the middle); the bridge to JS Promises (`wasm-bindgen-futures`) is not yet. The `futures` crate's suite is
  the 44th in the survey, 196 of 237 (the rest: thread pools, unwinding, 64-bit size checks, one futures 0.1 test).
  Survey then 6,357 of 6,511 (97.6%) over 44 crates, 6,161 of 6,274 without futures; sizes unchanged (median 0.76).
* **The address of a reference to a plain value** that arrived as a parameter or return value (slab's `key_of`,
  once_cell's `OnceRef<&str>`): such references are the value itself. Fixing it means giving only the references whose
  address is taken a pointer form, across calls; deferred as the riskiest remaining change, for about 4 tests.
  Checked 2026-11-27 that each of them fails loudly. One did not: a reference to a zero-sized value (slab's
  `key_of_zst`, a `&()`) is not stored, and `ptr as usize` of it gave a made-up number. Such pointers are now
  `ZstAddr`s: they still work as pointers (passed, compared, tested for null, which `NonNull::new` does through
  `ptr.addr()`), but `ptr as usize` throws. slab, smallvec, once_cell, arrayvec, indexmap, hashbrown, itertools and
  futures give the same outcomes as before, test for test.

**Where speed still goes, from the `words` benchmark (132 ms against 16 ms handwritten):** the default `HashMap` hasher,
SipHash, keeps its four u64 state words as BigInt fields of an object; every round function reads and writes them as
BigInt (a heap number each) around 32-bit arithmetic. Storing u64 struct fields as two 32-bit fields would remove that,
but changes the representation of every struct with a u64 field; it is the largest remaining speed lever for
`HashMap`-heavy code. (Since done, as [fields64.rs](compiler/src/fields64.rs): see the next section.)

## Overnight round (2026-11-26)

**u64 and i64 struct fields as two 32-bit numbers** ([fields64.rs](compiler/src/fields64.rs)): `o.v0` becomes
`o.v0$lo` and `o.v0$hi` where that is safe to decide by name (the field is 64-bit in every class that has it, only
plain structs have it, no pointer to it is taken, it never appears as a string). Functions that do 64-bit arithmetic
already work on halves, so reading and writing such a field is now plain number moves; code that wants the BigInt
builds it from the halves. Locals that only ever hold 64-bit values join the halves too. A xoshiro generator with u64
state runs twice as fast; SipHash and `words` are unchanged (about 80 ms and 130 ms). `JS_NO_SPLIT64=1` turns it off.

**time 0.3.55, nom 8 and regex 1.13** joined the survey. What they found:
* **A silent miscompile in the optimizer's `facts` pass**: it gave up after 12 rounds over a function's blocks, but
  facts found before every predecessor of a block is seen are optimistic, so stopping early kept facts that do not hold.
  In time's RFC 3339 parser (a long function after inlining) it deleted the branch for a numeric offset, so
  `+01:02` was an error. The pass now runs to a fixed point (and gives up, changing nothing, if it cannot), visiting
  blocks in reverse postorder so that it gets there in a few rounds. The chain resolution in `copies` had the same
  kind of cap; it now follows chains to the end, and leaves cycles alone.
* **`thread::sleep`** panicked ("can't sleep"); it now blocks for real where the host allows it (`Atomics.wait` under
  Node, Bun, Deno and in workers) and panics at once, saying why, on a browser's main thread
  ([tests/sleep.rs](tests/sleep.rs); [web/websys.mjs](web/websys.mjs) checks both cases in Chrome).
* **`Instant::now() - 5 s` underflowed**, as `Instant` counted from the page's start. It now counts from the time
  origin in Unix time, like `SystemTime`, still monotonic.
* **time's local offset** comes from js-sys `Date` with its `wasm-bindgen` feature, which the survey now enables.
* **`slice::from_ref` of a `String`, a `Vec` or a trait object** failed (regex's suite)
  ([tests/fromref.rs](tests/fromref.rs)).
* **A function pointer kept as an integer** (futures 0.1's compatibility layer, callback tables in atomics) can be
  turned back and called: functions given an address are remembered by it; calling an address that is not a
  function's fails clearly. A constant function pointer made from an integer (futures 0.1's sentinels `1` and `2`,
  compared and never called) is that bare address ([tests/fnaddr.rs](tests/fnaddr.rs)).
* **quickcheck 0.9 generated only empty vectors and zeros**, silently: rand 0.7's `StdRng` (ChaCha20) writes its
  `[u32; 64]` results through a pointer cast to `[u8; 256]`, which made a copy, so the u32s kept stale values and
  every `gen_range` came out 0. A pointer cast between arrays of different number types is now a typed view of the
  same memory ([tests/bytecast.rs](tests/bytecast.rs)). Every quickcheck property over vectors in the survey had been
  testing almost nothing; the totals below are the first honest ones for those crates.
* **`Error::provide`** (anyhow's backtraces): std's `Request` is a one-field wrapper of an unsized struct, kept as that
  struct, but a field projection on it looked for a `_0` property ([tests/provide.rs](tests/provide.rs)).
* **A cloned `HashMap` of `Copy` tuples shared its entries with the original**: hashbrown clones such a table by copying
  the buckets as raw memory, and the copy moved the tuple objects instead of duplicating them, so `*map.get_mut(k) =
  true` changed both maps (itertools' `duplicates` clones its iterator, map included; found once quickcheck generated
  real inputs) ([tests/mapclone.rs](tests/mapclone.rs)).
* **`limonite test` builds every test binary that compiles** (`cargo build --tests --keep-going`): before, one binary that
  does not compile (nom's `tests/issues.rs`) stopped cargo from building whichever others had not started yet.
* **`MaybeUninit<[T; 0]>::assume_init`** (slab's `get_disjoint_mut::<0>`) was unsupported
  ([tests/emptyuninit.rs](tests/emptyuninit.rs)).
* `LIMONITE_BACKEND=path` makes `limonite` and the harness use another build of the backend, to test a change while a long
  survey run uses the usual one. The size survey now prints sizes to 0.1 KB and takes its median from exact sizes:
  from whole kilobytes, the median had moved from 0.76 to 0.79 by rounding alone.

**Survey: 13,671 of 13,854 crate tests (98.7%) over 47 crates** have the same outcome as LLVM; the 51 survey programs
all match, median JS/wasm size 0.76 (unchanged; this round's runtime additions cost about 100 bytes brotli per
program). What is left, by cause: threads and sockets (by decision), unwinding (about 45, see TEST-CORPUS.md),
64-bit type sizes and alignments, files, Unix-only modules, test binaries that do not compile for 32-bit targets,
rand 0.5's entropy (it supports only `stdweb` on this target), a custom global allocator, and the address of a
reference to a plain value (slab's `key_of`, once_cell's `OnceRef`; deferred).

time: 7,000 of 7,010 (the rest: 8 alignment checks that assume 64-bit pointers, 2 that spawn threads). regex: 64 of 64.
nom: 246 of 269; the others are one test binary, `tests/issues.rs`, which does not compile for any 32-bit target
(`0x2000000000000000_usize`), and a check of 64-bit type sizes.

## JS-style async (2026-11-25)

`#[js::async_fn] async fn` compiles to a JS `async function`; `.await` works on `js::Promise` ([ASYNC.md](ASYNC.md),
stage 1). Rust futures are not supported yet. [jstests/async.rs](jstests/async.rs) checks interleaving, rejection through
`.settled()`, drop order across awaits, a `RefCell` held across an await while another task wants it, a panic rejecting
the Promise, and generic functions, against an expected-output file (`node harness/run.mjs jstests`).

[examples/async_card.rs](examples/async_card.rs) loads data on click with Solid signals, and `node web/async.mjs` clicks
through it in headless Chrome: loading state, success, an HTTP 500, and two quick clicks where the newer one wins. 6 of 6
steps right. It is 16.7 KB brotli against 14.1 KB for the counter card; the async part is an `async function`, its
`await`s and a one-line `$settle`, so the difference is mostly formatting and `to_uppercase`.

Writing it found two things about the example rather than the compiler. Two requests can finish out of order, so the card
keeps a click counter and ignores stale answers, as a JS version must. And Solid 2 shows a signal write to `get()` only
after it flushes, so two clicks in one tick read the same signal value; the counter is a plain `Cell` for that reason.

## How it differs from DESIGN.md

* Compiles the whole program at once from MIR, instead of storing an intermediate form per crate. Cargo builds every crate for MIR and
  generates all the JS when it links the binary.
* Targets `wasm32-unknown-unknown`; std does not build for `os = js`.
* References to immutable plain values are passed by value everywhere, not as an optimization (DESIGN 3.1, A8). Comparing the
  addresses of such references throws.
* Structs with one field collapse to the field, except named-field structs in the program itself.
* 142 std functions are replaced ([overlay.rs](compiler/src/overlay.rs), [shims.rs](compiler/src/shims.rs)). They are not
  optional, as DESIGN 7 wants: the representations of `Vec`, slice iterators and format arguments depend on them.
* Writing an array element through a pointer installs the new object; DESIGN 3.3 copies in place.
* `sort_unstable`/`sort` use a fixed pivot, because std compares element addresses taken from references.
* Formatting arguments are rendered when the format string is built.

## Not done

`panic = unwind`, threads (by decision), unwinding (`catch_unwind`), source maps, union punning, byte
access to structs, recursion limits. (Rust futures and irreducible control flow, once listed here, are done: see
ASYNC.md. JS exports are done: see EXPORTS.md.) The torture tests and gates 3 and 4 in DESIGN
have not been run. Optimizer passes are tested only by the programs above, not proven or fuzzed.

## Bugs the tests found that would have been silent

* rustc turns an inlined `clone()` of plain data into a MIR copy, even when the type is not `Copy`. It must clone.
* An `Fn` closure called through `FnMut` received a pointer where its body expected a value.
* A labelled enum constant did not equal the same plain number, so a comparison folded to `false`.
* The optimizer moved a call across another argument of the same `format!`.
* Splitting an object into variables ignored pointers to its fields, so a `RefCell` stayed borrowed.
* Removing a box from a variable removed the pointer stored inside it as well.
* A dead block's stale predecessor list removed a loop's exit test.
