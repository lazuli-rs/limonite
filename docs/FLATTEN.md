# Arrays of arrays, and unions with struct members

Status: built 2026-11-29, both as B (below): flat views over the rows (rt.js `flatOf`, `$reshape`, rows placed in their outer array by `$inField`), and unions as bytes with struct members as views (rt.js `$structAt`). Proposed the same day: The torture tests (docs/TORTURE.md, `pending/`) found both: values that
are silently wrong. This note says what breaks, two ways to fix each, and which one to take.

## Arrays of arrays

**Today.** `[[f32; 3]; 4]` is a JS `Array` of four `Float32Array(3)`, one typed array per row. Indexing (`a[i][j]`),
rows by value and by reference, iteration and `Vec<[u8; 4]>` all work. What doesn't is anything that sees the rows as
one run of elements, as Rust lays them out:

* `as_flattened`, `as_flattened_mut`, `as_chunks` on the flattened slice, and a cast to `[f32; 12]` read past the
  first row: `undefined` (`t06_flat_arrays`, **silent**). Writes through `as_flattened_mut` are lost.
* Addresses inside them: `&arr[2][1]` minus `&arr` is not the element's offset (`t03` A12, **silent**).
* Pointer arithmetic across rows, and an exposed address turned back into a pointer into another row (`t24`, a
  throw).

DESIGN.md (3.2) says nested arrays of scalars flatten (`[[f32; 3]; 4]` is a `Float32Array(12)`); the prototype never
did it.

**A: flatten, as DESIGN.md says.** One typed array for the whole value; a row is a window (rt.js `ArrWin` already is
one: a pointer to `[T; N]` inside a longer run), `a[i][j]` is `b[i * N + j]`. Every observation above is then free.
But every access to a nested array changes (place lowering, constants, field layouts, `$clone`, comparisons), and so
does `Vec<[T; N]>`: its buffer would be one typed array, so `push`, `insert`, `remove`, `swap` and sorts move N
elements at a time, in the Vec overlay (shims.rs) and in the runtime's Vec. `Vec<[u8; 4]>` (pixels, colours) is
common in Lazuli's kind of code, and its speed would move, either way.

**B: keep the rows, make the flat view a view.** Rows stay separate typed arrays, so indexing and Vec are untouched.
What sees the run gets a view over the rows: `as_flattened` and the cast to `[T; N * M]` give a slice over a proxy
that maps flat index `k` to `rows[k / N][k % N]`, for reads and writes (rt.js `winView` is the same idea for the other
direction, `[[u8; 4]]` over `[u32]`); a pointer past a row's end moves to the next row (as `$padd` now does for
structs in an array); and a row's address is its outer array's plus `i * size_of::<[T; N]>()`, told the way an
array field's is (`$inField`, docs/ADDRESSES.md), so A12 and the exposed round trip agree. Only programs that use the
flat view pay, and only there (a proxy is slower than a typed array, but those operations are rare).

**Take B.** It fixes the same tests, keeps the common paths (indexing, `Vec<[T; N]>`) as they are, and is mostly
runtime work in shapes that exist already. A is the cleaner representation, and worth revisiting if a crate in the
survey turns out to use flat views in a hot loop.

## Unions with struct members

**Today.** A union whose members are all numbers or arrays of numbers is its bytes, each member a typed view onto
them (rep.rs `byte_union`). Any other union keeps each member apart (a class with one field per member), which is
right only when the member read is the one last written. `union U { f: f64, u: u64, s: H }` with
`struct H { lo: u32, hi: u32 }`, written as `f` and read as `s.hi`, gives `undefined` (`t08_unions`, **silent**).

**A: refuse.** Mark such a union `Unsupported` when it has a struct member and another member overlapping it. Loud,
but it would also refuse the unions that use one member at a time (a free list's `union Slot { value: T, next: u32 }`
in arena code), which work today.

**B: bytes, for struct members too.** A union is its bytes when every member is plain: numbers, arrays of numbers,
and structs of those (cg.rs `byte_layout` describes exactly these). A struct member read whole is decoded from the
bytes (`$layout.get`), and written whole is encoded (`$layout.set`); a member's field (`u.s.hi`) is a place at the
union's offset plus the field's, read and written through the bytes (as rt.js `U128At` is for a `u128` member); a
pointer to a member is a byte pointer into the union (`BlkPtr` with the member's layout). Unions with other members
(a `T` that is a String, a Box, an enum kept as a JS value) stay as they are, members kept apart.

**Take B.** It is contained (rep.rs's `byte_union` test and the union branches of cg.rs `field`, `rvalue` and
`store`), keeps the unions that work today working, and fixes punning wherever the members have bytes, which is the
case punning needs.

## Checks for either

The pending tests (`t06`, `t03`, `t08`, `t24`) move to tests/ when they agree; the harness, port's tests, the survey
(the crates that use arrays of arrays: image-ish ones, sha2, crc32fast, uuid, rand), and Lazuli's examples
byte-for-byte for the output size: B should not change a program that uses neither.
