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

* **Arrays of arrays.** Fixed (docs/FLATTEN.md): `t06`, `t24`, `t03`'s A12 for arrays. Left: the address of an
  element of a row reached through `Vec`'s indexing (`&v[1][1]` of a `Vec<[u32; 2]>`) is refused, loudly: a reference
  to a plain value there is not followed (docs/ADDRESSES.md).
* **Unions and transmutes.** `t08_unions`: one line left, an f32 signaling NaN stored in a union comes back quieted.
  An f32 is a JS number, and V8 quiets a signaling NaN made into a double (`$u32f`), so it can't be kept: a platform
  limit, as x87's on i686 (Rust's docs for `f32::from_bits` say some targets quiet them).
  `t09_nullable_niches` (one part left, loud: `Option<&u32>` transmuted to a pointer is a pointer to a copy, since a
  reference to a plain value stored in a value is the value, docs/ADDRESSES.md "Left out"; its address can't be
  compared or taken), `t10_nested_options` (nested Options as bytes, refused now, no longer read as numbers), `t13_numeric_enums`
  (now refused, loudly, where it uses a `#[repr(u64)]` enum with a discriminant wider than 32 bits, `loud/enumwide.rs`;
  what came before it agrees), `t11_option_slices`
  (one check left, now loud: a shared `as_slice` of a plain value holds a copy, so `ptr::eq` with the payload
  can't be answered and throws; cg.rs `$oneOf`, `Copied`): transmutes and byte reads refused or wrong.
* **Known.** `t23_arena_graph`: references stored in memory (docs/ADDRESSES.md "Left out", `addr_stored.rs`).
* **Unspecified natively.** `t26_inplace`: every value agrees; `collect`'s capacities and in-place buffer reuse
  differ, neither of which std promises.

The JS boundary's (T33 to T36, and T38) are jscrates: `jscrates/boundary` (T35, every boundary type both ways, and
T38, `JsString` against `String`, both against the same crate built by wasm-bindgen, `oracle.sh`), `jscrates/throws` (T33, T34: a panic with a `RefMut` live, a JS
exception through three Rust frames, both poisoning; a fallible import's an `Err`) and `jscrates/wasm-split-fn`'s
round trips (T36, `#[wasm]` functions at each type's extremes). Not built: T33's fresh instance in the same process.

Fixed by these tests: JS exceptions through Rust frames now poison, the drop-in wasm-bindgen's `&mut [T]`,
`Vec<String>`, `Box<[T]>` and 64-bit arrays (T33 to T36), a JS string refused as a `JsString` argument (and a number
as a `Number`: the drop-in macro's `is_type_of`), js-sys's `Map` and `JsString::iter`, `concat`, `is_valid_utf16`
(T38), the transmutes of `Option<Box<T>>`, `Option<&dyn T>`,
`Option<&[T]>` and `Option<fn()>` to and from pointers, and a struct with an `Option<NonZeroU8>` field as bytes
(`t09`), all of `t03` (container_of from a number field and through a nested struct, A10; a Vec's
buffer taken over as another element type, A15; byte copies of structs that hold a Box or a String, and of an array
of Boxes, A16; tags in a pointer's low bits, A17; a whole write of an array's element seen by a pointer into its array
field, A5), BTreeMap's mutable iterators (`t28`), `ptr::read` of an element (A6), one type with two
instances of a generic trait sharing a vtable (`t21`), NaN constants' sign and payload (`t17`), `{}` of a `&mut` to a number printing `[object Object]` (`t04`), unsigned-repr enums in signed arrays, 64- and 128-bit-repr enums' casts, arrays of structs as bytes, `read_unaligned` of a struct (`tests/enumrepr.rs`), `realloc` of a block of structs, a sort over an `alloc`ed `[u64]`, `NonNull::dangling()` in a generic fn (`t01`, `tests/rawblocks.rs`), a whole local written through a pointer (`tests/wholewrite.rs`), `swap` on a `[[u8; 4]]` view of `[u32]` (`t07`), a String's pointer after `reserve` (`t37`), an f64 printed as a tie between two 17-digit decimals (`tests/fmtfloattie.rs`), a byte union's array member written whole and a u128 member built (`tests/byteunions.rs`), `Option::as_slice`/`as_mut_slice` and `next_chunk` on `filter_map` (`tests/optslices.rs`), `Rc::make_mut` of a slice or str (`t19`, `tests/rcmakemut.rs`), writes and moves through `map_addr`/`with_addr`'d pointers and `NonNull::addr` (`tests/tagptrs.rs`), arrays of one-byte Options with a niche as bytes (`tests/nicharrays.rs`), unions with struct members (`tests/structunions.rs`, docs/FLATTEN.md), arrays of arrays as one run (`t06`, `t24`, `tests/flatrows.rs`), `vec![[0u8; N]; M]` (`tests/veczeroed.rs`).
