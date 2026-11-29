# Programs for work in progress

`node harness/run.mjs pending/` runs them; the default harness run leaves them out.

* `pending/*.rs`: programs a change in progress is to make agree with their native build. Each moves to `tests/`
  when it does. Today: `addr_stored.rs`, the case docs/ADDRESSES.md leaves (references stored in memory), and the
  torture tests of docs/TORTURE.md that don't agree yet (below).
* `pending/loud/*.rs`: programs the JS must stop on, with the error their first line names (`// loud: <text>`),
  however they run natively: what a design leaves refused on purpose. `enumwide.rs`: an enum with a discriminant wider than 32 bits. (docs/REFERENCES.md's, through
  function pointers and `dyn` methods, get their answers since docs/ADDRESSES.md step 5, and moved to `tests/`).

## The torture tests that don't agree yet (2026-11-29)

Each was written from its row of docs/TORTURE.md, Miri-clean on i686, and is unchanged; what it found, by area.
**Silent** marks a wrong value with no error, the worst kind (docs/DESIGN.md 3.1's contract).

* **Arrays of arrays and byte views.** `t06_flat_arrays` (**silent**: `as_flattened` and a cast to `[f32; 4]` read
  past the first row, the arrays not flattened as DESIGN 3.2 says), `t03` A12 (**silent**: addresses inside nested
  arrays), `t24` exposed
  provenance into a nested array.
* **Field pointers and container_of.** `t03` A5 (**silent**: a pointer into an array field of a Vec's element, stale
  after the whole element is written; for a local it is fixed, `tests/wholewrite.rs`), A10 (back to the struct from a field: refused for a local, **silent** `undefined` from an array field's
  element, refused two levels up), `t22_intrusive_list` (a field that is a struct; a scalar field of a local), A16
  (copying a struct holding a Box as bytes).
* **Pointers through map_addr.** `t24_tagged_ptrs`: everything agrees but an exposed-provenance round trip into a
  nested array (the arrays-of-arrays item above).
* **Unions and transmutes.** `t08_unions`: one line left, an f32 signaling NaN stored in a union comes back quieted.
  An f32 is a JS number, and V8 quiets a signaling NaN made into a double (`$u32f`), so it can't be kept: a platform
  limit, as x87's on i686 (Rust's docs for `f32::from_bits` say some targets quiet them).
  `t09_nullable_niches`, `t10_nested_options` (nested Options as bytes, refused now, no longer read as numbers), `t13_numeric_enums`
  (now refused, loudly, where it uses a `#[repr(u64)]` enum with a discriminant wider than 32 bits, `loud/enumwide.rs`;
  what came before it agrees), `t11_option_slices`
  (one check left: a shared `as_slice` of a plain value holds a copy, so `ptr::eq` with the payload is false;
  cg.rs `$oneOf`): transmutes and byte reads refused or wrong.
* **Known.** `t23_arena_graph`: references stored in memory (docs/ADDRESSES.md "Left out", `addr_stored.rs`).
* **Unspecified natively.** `t26_inplace`: every value agrees; `collect`'s capacities and in-place buffer reuse
  differ, neither of which std promises.

Fixed by these tests: BTreeMap's mutable iterators (`t28`), `ptr::read` of an element (A6), one type with two
instances of a generic trait sharing a vtable (`t21`), NaN constants' sign and payload (`t17`), `{}` of a `&mut` to a number printing `[object Object]` (`t04`), unsigned-repr enums in signed arrays, 64- and 128-bit-repr enums' casts, arrays of structs as bytes, `read_unaligned` of a struct (`tests/enumrepr.rs`), `realloc` of a block of structs, a sort over an `alloc`ed `[u64]`, `NonNull::dangling()` in a generic fn (`t01`, `tests/rawblocks.rs`), a whole local written through a pointer (`tests/wholewrite.rs`), `swap` on a `[[u8; 4]]` view of `[u32]` (`t07`), a String's pointer after `reserve` (`t37`), an f64 printed as a tie between two 17-digit decimals (`tests/fmtfloattie.rs`), a byte union's array member written whole and a u128 member built (`tests/byteunions.rs`), `Option::as_slice`/`as_mut_slice` and `next_chunk` on `filter_map` (`tests/optslices.rs`), `Rc::make_mut` of a slice or str (`t19`, `tests/rcmakemut.rs`), writes and moves through `map_addr`/`with_addr`'d pointers and `NonNull::addr` (`tests/tagptrs.rs`), arrays of one-byte Options with a niche as bytes (`tests/nicharrays.rs`), unions with struct members (`tests/structunions.rs`, docs/FLATTEN.md).
