# Torture tests

Each test combines several decisions from [DESIGN.md](DESIGN.md), because they fail at the seams. Every program must be
Miri-clean on `i686-unknown-linux-gnu` and is compared with LLVM `wasm32-wasip1` under Node. "Breaks" names the naive
choice that the test is meant to catch.

Order of work: T06–T08, T13, T15–T17 need only `core`. T01 needs `core` plus the allocator symbols. The rest need `alloc`, and T27,
T31 and the panic and boundary tests also need the std layer.

## Memory model

| # | Test | Combines | Breaks |
|---|---|---|---|
| T01 | hand-written `MiniVec<T>` over raw `alloc`/`realloc`/`dealloc`, for `u8`, `u64`, `Point`, `Option<Box<T>>`, `()` | blocks, typing on first access, ZST | one element type per block |
| T02 | `&mut` to a field of a struct in a slice; write it, read through the slice, then swap elements | `FieldRef`, identity, swap | swap by exchanging references |
| T03 | the 20 aliasing tests in [evidence/aliasing](evidence/aliasing/src/lib.rs) | all of DESIGN 3.1 | identity-only pointers |
| T04 | `mem::replace`, `take` and `swap` over `&mut` to: local, field, array element, box contents, enum payload | direct vs indirect places | in-place write clobbering the returned value |
| T05 | move out of a field in one branch only, reassign, observe the moved value and drop order | drop flags, moves | alias left behind by a move |
| T06 | `[[f32; 3]; 4]`: `as_flattened`, `as_chunks`, row refs, transmute to `[f32; 12]` | flattened arrays, windows | array of arrays |
| T07 | read a `[u32]` as `[u8]` and back, unaligned reads, `align_to`, hand-written `memchr` | typed-array views | plain arrays |
| T08 | `union` of `f64`, `u64` and `[u8; 8]`; `to_bits` round trips | punning, BigInt, typed arrays | value-level unions |

## Enums and niches

| # | Test | Combines | Breaks |
|---|---|---|---|
| T09 | `Option<&T>`, `Option<Box<T>>`, `Option<NonZeroU8>`: `size_of`, `transmute` to pointer or integer, `as_mut` chains | nullable options, niches | `None` as an object |
| T10 | `Option<Option<Option<bool>>>`, `Result<Option<Box<T>>, ()>`, transmute to `u8` where the layout allows | nested nullability | `null` meaning two things |
| T11 | `Option::as_slice`, `as_mut_slice`, `<[_; N]>::from_fn`, `filter_map().next_chunk()` | `byte_add(offset_of!)` in `core` | treating a nullable as payload-less |
| T12 | state machine: `*self = match mem::replace(self, Tmp) {…}`, 12 variants sharing field names | enum class, slot sharing | stale payload after overwrite |
| T13 | `#[repr(u8)]` and default-repr enums cast from bytes; `match` on `Ordering` values from `sort_by` | numeric enums | string tags |
| T14 | singly linked list: push, pop, reverse, `while let Some(node) = cur.as_mut()` cursor | `Box` identity, nullable, borrow forwarding | pointer wrappers in the output |

## Integers

| # | Test | Combines | Breaks |
|---|---|---|---|
| T15 | `u64`/`i128` wrapping, checked, overflowing and saturating ops at every boundary; shifts of 0, 31, 32, 63 | BigInt, pair lowering | pair carry bugs |
| T16 | SipHash, xorshift128+, FNV-1a and CRC64 against known vectors, with the state in locals, fields and arrays | pair lowering across storage | conversion at edges |
| T17 | `usize` wrapping at 2^32, `isize::MIN`, float-to-int saturation, NaN, `-0.0`, `f32` rounding | 32-bit width | unmasked arithmetic |

## Ownership, dyn and closures

| # | Test | Combines | Breaks |
|---|---|---|---|
| T18 | `Rc<RefCell<Vec<Box<dyn Shape>>>>` with `Weak` back-links; mutate through one alias, read through another, log drops | Rc, RefCell, dyn, drop order | copied cells |
| T19 | `Rc<str>`, `Arc<[Point]>`, `Rc<dyn Tr>`, `Rc::into_raw`/`from_raw`, `Rc::ptr_eq` | unsized tails, `container_of` | header and tail in one array |
| T20 | closure capturing `&mut u64` and a moved `Vec`, stored in a struct, called through `Box<dyn FnMut>`, then panicking | env object, cells, BigInt, poison | boxed-local aliasing |
| T21 | supertrait upcast, `Any::downcast_ref`, generic methods via vtable, name collisions between two traits | vtable naming, `TypeId` | name-only slots |
| T22 | intrusive doubly linked list with `container_of` and raw pointers | `ProjRef`, parent layout | references losing their container |
| T23 | arena with `&'a` nodes, `Cell<Option<&'a Node>>` cycles, pointer-keyed visited set | addresses, K2 | inconsistent addresses |
| T24 | tagged pointers: `map_addr`, expose and from-exposed round trip | `BytePtr` | addresses as numbers |

## Library scale

| # | Test | Combines | Breaks |
|---|---|---|---|
| T25 | `Vec` fuzz: random push/insert/remove/drain/retain/splice/dedup/sort on structs, against a model, overlay on **and** off | blocks, `move_cells` | overlay unsoundness |
| T26 | in-place collect `Vec<Point>` to `Vec<[i32; 2]>` to `Vec<u64>` | retyping | one retype per block |
| T27 | `HashMap<String, Vec<Rc<T>>>` and `HashMap<u64, u64>`: insert, remove, rehash, `entry`; `hashbrown` from crates.io, unpatched | mixed blocks, u64 words | refusing two granularities |
| T28 | `BTreeMap<String, Box<dyn Tr>>` range and split | uninit arrays, raw parent links | typed blocks |
| T29 | `String`: multi-byte slicing, `find`, `split`, `make_ascii_uppercase`, `from_utf8` errors, `{:?}`, float formatting | byte strings, `&mut str` | JS strings |
| T30 | async: joined futures over borrowed state, drop mid-poll, `select` | coroutine fields, Pin | saved locals keyed by state index |
| T31 | `serde_json` and `regex` round trips, unmodified | everything | |
| T37 | `String` whose storage changes form while `as_ptr`, `as_bytes`, `&mut str` and `as_mut_vec` results are in use; `from_utf8_unchecked` over a `Vec<u8>`; offsets from subtracting `as_ptr` values; `into_bytes` and back | two-form strings, K2 | a pointer into a discarded form |
| T38 | `JsString` against `String`: equality, `HashMap` key, JS `Map` key, lone surrogates, U+FEFF first, non-ASCII | separate string types | treating one as the other |

## Panics and boundary

| # | Test | Expected |
|---|---|---|
| T32 | nested `#[track_caller]` unwrap, index, overflow and `RefCell` panics | message and location equal the oracle's |
| T33 | panic while a `RefMut` is live, then call an export again | `RustPoisoned`; a fresh instance works |
| T34 | JS callback throws through three Rust frames; same with a fallible import | poisons; returns `Err` |
| T35 | round trip of every boundary type, including `u64::MAX`, lone surrogates, empty slices, `Option<&str>`, nested `Option` | exact values; lone surrogates become U+FFFD |
| T36 | the same boundary crate compiled to wasm and called from JS-compiled Rust | same results as T35 |

## Harness self-checks

The harness must fail on each of these, or it proves nothing: a wrong expected value, a swallowed panic, a JS
syntax error, a missing export, an empty output, a timeout, and a test that never ran.
