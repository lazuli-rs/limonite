# rustc_codegen_js: design

Status: proposed, 2026-11-25. Nothing here is implemented. Section 11 says what the prototype has to prove.

A rustc codegen backend that compiles monomorphized MIR to readable JavaScript (ES modules). The first
milestone has no UI: an unmodified crate compiles to readable JS whose behavior matches LLVM's.

Claims marked **[V]** were verified while writing this and can be rerun from [evidence/](evidence/README.md).
Everything else is reasoning, and the prototype has to check it.

## 1. Decisions

| # | Question | Decision |
|---|---|---|
| 1 | Memory model | Objects by default, byte views on demand. An aggregate place is a JS object. A pointer is anything with a `.$v`. A pointer used at the wrong type goes through layout descriptors. |
| 1a | Scalar arrays | Typed arrays over `ArrayBuffer`, so punning between scalars is ordinary aliasing. Nested arrays are flattened. |
| 1b | Strings | `&str` and `String` keep Rust's UTF-8 semantics exactly. `JsString` is a separate Rust type, and conversion is written in the source or the import's signature (`js-sys`'s `==` is the exception). Storage: byte arrays first, then the two-form object in 3.8 once live pointers are proven. |
| 2 | Enums | Option-like becomes `T \| null`; fieldless becomes its number; everything else is one class per enum with a numeric `$tag`. |
| 3 | Integers | ≤32 bits are Numbers. 64/128 bits are BigInt in fields, parameters and APIs. A function-local pass lowers 64-bit mixing code to u32 pairs. |
| 4 | dyn, fn, closures | `{p, vt}` with named vtable methods, plain JS functions, and an environment object plus a top-level function. |
| 5 | Panics | Two settings: Cargo's `panic = "unwind" \| "abort"`, and a host policy for fatal failures. The prototype implements abort + poison; unwind is required before UI work and then becomes the default. |
| 6 | ABI | Typed boundary through `#[link_name]` descriptors. Only boundary types cross JS↔wasm, by copy or opaque handle. |
| 7 | Target | `arch = wasm32`, `os = js`. A custom arch is not possible (section 8). |
| 8 | Oracle | LLVM `wasm32-wasip1` under Node, gated by Miri. Not the native host. |
| 9 | Runtime checks | Keep every check in Rust's semantics, as one short line each. Remove work that is not a check (section 6.1). |
| 10 | Codebase | New backend (confirmed by the user). The spike is inspiration only (section 10). |

## 2. What the prior art taught us

The spike ([GoldStrikeArch/topcoat, `spike/rust-js`](https://github.com/GoldStrikeArch/topcoat/tree/spike/rust-js/spike/rustc-codegen-js),
commit `f325bc9`) is well past a spike: about 24k lines, a 2,567-line contract, source maps, a minifier,
chunking, async, and `core` + `alloc` in its sysroot. It proves that the approach works. Its own numbers also
show where its value model stops.

* **Speed.** Its store benchmark runs at 4.6 ms against Melange's 0.077 ms, which is **60x slower**, and the
  minified output is 16.5x larger gzipped (its `bench/RESULTS.md`).
* **Strings.** `&str` is a JS string while `String` is a `Vec<u8>`, so `push_str` re-encodes its argument.
  Reproducing that path costs 1,083 ns per row label, against 58 ns with pre-encoded literals and 39 ns with
  raw JS strings **[V]**. A row costs about 2.3 µs in its benchmark (4.6 ms over about 2,000 rows), so
  strings look like roughly half of the gap. The rest was not profiled.
* **Fidelity.** A heap block there holds one element type and is retyped once. `hashbrown`, `align_to`,
  `Rc<str>`, `Rc::from_raw` and serde's float path are refused by design, so `std::collections::HashMap`
  cannot work. That rules out the "unmodified crate" milestone.
* **Linking.** Items are compared as printed text across crates, so the sysroot has to be rebuilt whenever an
  emit-affecting flag changes.

Good ideas to keep: zombies (unsupported code errors only if reachable), whole-program DCE at `link`, hashed
names that do not depend on the crate, readable locals from `VarDebugInfo`, `panic=abort` with full
`track_caller`, and output-size budgets per test.

## 3. Pointers and memory

### 3.1 Why object references are sound

A readable backend wants `&Point` to *be* the JS object. That loses information: the object does not know which
array it lives in. Rust's aliasing rules decide which losses are allowed. Each row below is a test run under
Miri on a 32-bit target, with Stacked Borrows (SB) and Tree Borrows (TB) **[V]**:

| Test | Pattern | SB | TB | Consequence |
|---|---|---|---|---|
| A4 | use `&mut T` after a raw write replaced the place | UB | UB | a reference may be an object identity |
| A14 | use `&T` derived from a cell, across a cell write | UB | UB | same, for `UnsafeCell` |
| A8 | read `&i32` after a raw write | UB | UB | `&scalar` may be passed **by value** as an optimization |
| A5 | raw field pointer survives a raw write of the whole struct | ok | ok | raw field pointers are lazy projections (3.4) |
| A6 | bitwise duplicate, then mutate the original | ok | ok | `ptr::read` of an aggregate clones |
| A7 | whole write through `r as *mut T` | ok | ok | writing an aggregate overwrites in place |
| A10 | `container_of` from a raw field pointer | ok | ok | field pointers know their parent layout |
| A12 | `&v[1] as *const _ as usize` equals pointer arithmetic | ok | ok | addresses must be consistent (gap K2) |
| A13 | one `UnsafeCell` aggregate seen through two aliases | ok | ok | writes through a cell keep object identity |
| A15 | reuse a `Vec<T>` buffer as `Vec<U>` | ok | ok | blocks can be retyped |
| A16 | byte-wise `memcpy` of a struct holding pointers | ok | ok | byte copies move pointers, not just bits |
| A17 | tagged pointers with `map_addr` | ok | ok | pointers support arbitrary byte offsets |
| A18 | move out of a field, then reassign it | ok | ok | a move must not leave an alias behind (3.3) |
| A19 | unaligned word read from bytes | ok | ok | byte assembly path |
| A20 | rewrite an enum through a raw pointer | ok | ok | enum writes keep identity |
| A1 | raw child pointer used after assigning the parent | UB | ok | supported anyway (3.3) |
| A2, A11 | reach outside a *reference's* own object | UB | ok | **loud runtime trap** where the container is unknown |

**The contract.** Programs accepted by Stacked Borrows must behave correctly, except for the gaps in section 9.
Programs accepted only by Tree Borrows either work or throw a named error. A silent wrong answer is a bug.

### 3.2 Places and values

| Rust type | JS storage |
|---|---|
| struct, tuple, closure, coroutine | instance of an emitted class (`class Point { x; y }`) |
| payload enum | instance of one class per enum (section 4) |
| `[T; N]` and heap blocks of scalars | typed array; nested arrays flatten (`[[f32; 3]; 4]` is a `Float32Array(12)`) |
| `[T; N]` and heap blocks of anything else | JS `Array` |
| `bool` / `char` in a scalar block | `Uint8Array` / `Uint32Array` |
| `i64`, `u64` in a scalar block | `BigInt64Array` / `BigUint64Array` |
| `repr(transparent)`, `MaybeUninit<T>`, `ManuallyDrop<T>` | the inner value; uninit is `undefined` |
| `UnsafeCell<T>`, `Cell<T>`, `RefCell<T>` | real objects with a `value` field, so aliases share a container |
| ZST | `undefined` |

Aggregates are **indirect**: they have identity. Scalars, pointers, `T | null` options and fieldless enums are
**direct**: they are plain JS values, so pointing at one needs a container.

### 3.3 One rule for writes

> An initialized aggregate place keeps the same JS object until it is moved out of, deallocated or retyped.

* Assigning to an initialized aggregate place copies fields into it, using an emitted per-class `set`. It
  costs 0.45 ns for 4 fields, against 19.7 for `Object.assign` and 170 for delete-and-assign **[V]**.
* Assigning to an empty place (`undefined`) installs the object.
* `Copy` operands and `ptr::read` clone with an emitted literal (4.2 ns) **[V]**.
* Moving out of a local that has never been raw-borrowed is an alias, and the next assignment installs.
  Borrow checking makes this safe. If the local *is* raw-borrowed anywhere in the body, the move clones.
* `mem::swap`, `mem::replace` and `ptr::swap` exchange contents, not objects.

`Vec` shifting (`insert`, `remove`, `drain`, sort) would copy fields for every element. The sysroot overlay
(section 7) gives those paths a `move_cells` intrinsic that moves object references, asserting the sources are dead.

### 3.4 Pointer forms

Every pointer to a sized value answers `p.$v` (get and set). `$` cannot appear in a Rust identifier, so the
name is safe from collisions.

| Form | Used for | `.$v` |
|---|---|---|
| the object itself | `&Agg`, `&mut Agg`, `Box<Agg>`, and raw pointers made from them | returns itself; setting copies fields |
| `Cell { $v }` | a borrowed direct local, `Box<i32>` | the field |
| `FieldRef` (one small class per field) | `&mut s.x` where `x` is direct | `this.o.x` |
| `Elem { b, o }` | pointers into arrays and heap blocks; arithmetic | `this.b[this.o]` |
| `ProjRef { p, key }` | `&raw (*p).f`, re-resolved on every access (A5) | `this.p.$v[key]` |
| `BytePtr { base, desc, off }` | anything punned, tagged or misaligned | decode and encode through descriptors |
| `Addr { a }` | dangling, integer-made | throws |
| `null` | null | throws |

Every aggregate class provides `$v` on its prototype, so `&T as *const T` is a no-op, and a raw pointer may hold
either an object or an `Elem`. Slices are `{ b, o, n }`. `&[T; N]` uses the same record, so unsizing is the identity
and a window into a larger array needs no accessor tricks.

`Box<Struct>` is the struct object, so `Option<Box<Node>>` is `Node | null`, and a Rust linked list is an ordinary
JS linked list. `Rc<T>` points at its `RcInner` object.

Why `.$v` and not a bare `{b, o}` pair? When one site sees many kinds of pointer **[V]**:

| | monomorphic | 5 kinds mixed |
|---|---|---|
| V8, `{b,o}` | 1.0 ns | 9.4 ns |
| V8, `.$v` | 1.1 ns | 1.6 ns |
| JSC, `{b,o}` | 0.8 ns | 2.4 ns |
| JSC, `.$v` | 1.1 ns | 5.3 ns |

Both are cheap when monomorphic. `.$v` wins clearly on V8 and loses by about 2x on JSC. Readability, and room for
the punned forms, settle it. Loops over a slice still compile to `s.b[s.o + i]`, with no pointer objects (0.3–0.4
ns per element **[V]**).

### 3.5 Punning

A cast that changes layout (`*T → *U`) consults a **layout descriptor**: size, plus the list of (offset, scalar
kind, field path). Descriptors are emitted only for types that reach such a cast.

1. **Scalar block to scalar type:** a new typed-array view over the same `ArrayBuffer`. This is exact aliasing,
   and it covers `memchr`'s `*u8 → *usize` reads, `align_to`, `bytemuck`-style code, and `hashbrown`'s control words.
2. **The target type exists at that offset:** resolve to the sub-place. This covers `container_of`, the
   `Option::as_slice` code in `core` (which does `byte_add(offset_of!(Self, Some.0)).cast()` **[V]**), and `RcInner`.
3. **Anything else:** a `BytePtr` encodes or decodes on access. Copying a range that covers whole fields moves the
   values, pointers included (A16). Reading half a pointer as an integer exposes its address.

### 3.6 Heap blocks

`__rust_alloc` returns an untyped block. The first typed access makes it **uniform**: an `Array` or typed array of
that element. An incompatible typed write makes it **mixed**: raw bytes plus a map from offset to value (about 3 ns per
lookup **[V]**). Mixed blocks keep `hashbrown<K, V>` correct when `V` holds objects; the overlay makes the common
case fast.

The overlay patches `RawVec`, which erases its element type to `NonNull<u8>` **[V]**, so that it allocates typed
storage and casts nothing on each access. It also answers `Box::new` with an intrinsic. `dealloc` poisons the block.

Small `Uint8Array`s are cheap up to 64 bytes (16–18 ns) and slow at 256 (199 ns) **[V]**, because V8 moves them
off-heap. Byte blocks above 64 bytes therefore come from pooled arenas. Plain arrays are not an alternative: pushing bytes
into one is 5x slower than into a `Uint8Array` (189 against 37 ns per label **[V]**).

### 3.7 Addresses

Addresses are synthetic, assigned on first request and kept in a `WeakMap`. They are never null, are aligned to the type,
and are consistent within a block. `expose_provenance` registers the block so that an integer can become a pointer
again; strict-provenance `with_addr` yields a `BytePtr`.

### 3.8 Strings

`&str` is `{ b: Uint8Array, o, n }`, exactly a `&[u8]`. A literal is a hoisted constant, `$s("hello")`, encoded on first
use, which keeps its JS string for free conversion back. Slicing is O(1), `String` derefs in O(1), and `&mut str` works.
Crossing to JS costs about 30 ns for a 25-byte `TextDecoder` decode **[V]**.

A literal passed straight to a JS import is emitted as a plain JS string, `console.log("hello")`, with no bytes involved.

The cost is some readability (`$s("...")`) and a decode when a *computed* string reaches the DOM. In exchange, all of
`core::str` runs unmodified, with predictable costs. The prototype uses this form.

**Built** (see [PROTOTYPE.md](PROTOTYPE.md)): **a two-form object.** [rstr.js](evidence/strings/rstr.js) holds a native JS string, the UTF-8 length, an ASCII
flag, and bytes built on demand. Joining stays native; ASCII slices are native substrings; `as_bytes` builds and caches the
bytes; an in-place edit drops the JS string. It matched real UTF-8 over 500,000 fuzzed operations. Building labels cost
10 ms, against 93 for byte arrays and 6 for native strings (V8); JSC gave 7.3, 46 and 6.9 **[V]**. Those are hand-written
JS, without `format!`. Before it replaces byte arrays it needs: pointers that stay valid when the form changes (T37),
conversion between `String` and `Vec<u8>` for unmodified crates, and a memory measurement.

**Rejected:** UTF-16 semantics for `String` (changes `len`, slicing and `as_bytes`; 26 of 32 popular crates use byte-level
string APIs), and one JS character per UTF-8 byte (garbled non-ASCII text in a debugger, and slower than the object).

## 4. Enums and niches

| Shape | JS value | Example |
|---|---|---|
| fieldless | its discriminant, as a number, with the name in a comment | `case 1: // Some` |
| two variants, one empty, the other with one non-nullish payload | `payload \| null` | `Option<i32>`, `Option<Box<T>>`, `Poll<T>` |
| anything else | one class per enum, `$tag` plus the union of field names | `Shape.Circle(2)` |

* "Non-nullish" is a property of the payload's representation, so `Option<Option<T>>` falls through to the
  class form. `null` always means `None` or a null pointer; `undefined` always means uninitialized.
* **Numbers, not names**, for fieldless enums: they order, transmute from `u8`, and store in `Uint8Array`. The spike uses
  strings, which makes `transmute::<u8, E>` impossible without `repr(u8)`.
* **One class per enum** keeps one hidden class, so a 6-variant match runs in 1.15 ns, against 3.1–3.3 ns with a shape per
  variant **[V]**, and overwriting in place never changes shape. Variants sharing a field name share the slot. Above 8
  distinct names, fields become positional.
* Nullable options read at 0.48 ns and build at 0.46 ns, against 0.94–1.14 and 3.3 ns for objects **[V]**. They are direct,
  so `&mut Option<T>` is a `Cell`, `FieldRef` or `Elem`.
* Layout (niches, tag offsets, `size_of`) always comes from rustc. The JS shape is independent of it, and
  descriptors translate where code can observe bytes.

## 5. Integers

* `usize` is 32 bits. `i32` uses `| 0`, `u32` uses `>>> 0`, multiplication uses `Math.imul`, and `f32` uses `Math.fround`.
* 64- and 128-bit integers are BigInt, wrapped with `BigInt.asIntN`/`asUintN`. JS-facing APIs show `bigint`, as wasm's do.

BigInt alone is not enough **[V]**:

| | V8 BigInt | V8 pair | JSC BigInt | JSC pair |
|---|---|---|---|---|
| multiply and add | 2.5 ns | 2.8 ns | 28.6 ns | not measured |
| SipHash round | 233 ns | 19 ns | 472 ns | 10 ns |
| `hashbrown` group probe | 29.5 ns | 1.5 ns | 74 ns | 1.2 ns |

So a **pair-lowering pass** splits a 64-bit local into two u32 locals when its value web contains rotates, shifts, bitwise
mixing, or loads from scalar blocks, and converts at the edges. `hashbrown` picks `u64` group words on `wasm32` **[V]**, so
this matters for every `HashMap`. Conversion cost at call boundaries is not yet measured. If it dominates, the fallback
is pairs in internal signatures, with BigInt only at JS-facing edges.

## 6. Calls, dyn, panics and ABI

**dyn, fn and closures.** `&dyn Tr` is `{ p, vt }`. A vtable is an object with rustc's slots under readable names:
`{ $drop, $size, $align, draw, area }`, with slot numbers added where names collide. A function pointer is the JS
function. A closure is a class of captures plus a top-level `closure$0(env, x)`; passing one to JS wraps it in an arrow
function. Coroutines are classes with `$state` and one field per saved local.

**Panics in abort mode** (the prototype). The panic runs the hook and throws `RustPanic extends Error`, carrying the message
and Rust location. No destructors run, so guards and `RefCell` flags may be wrong. Under the default `onFatal: "poison"`, later
calls to the instance's exports throw `RustPoisoned`. A JS exception crossing Rust frames is treated the same way, unless the import
is declared fallible, which maps it to `Result<T, JsValue>`. Stack overflow surfaces as `RangeError` and is fatal in both modes.

Module instances are cheap, so `should_panic` tests can each use a fresh instance and need no separate process. Cleanup
blocks stay in the IR from the start.

**Panic settings.** The final application chooses, never a library:

| Setting | Values | When |
|---|---|---|
| `panic` (the ordinary Cargo profile key, whole program including the sysroot) | `unwind`, `abort` | compile time |
| `onFatal`, for abort-mode panics, stack overflow and foreign exceptions that skipped drops | `poison` (default), `continue`, `restart` | chosen by the host when it creates the module instance |

`panic = "unwind"` maps cleanup blocks to `try`/`finally`, emitted only where a drop is observable (6.1), and supports
`catch_unwind`. Frameworks build component and event-handler boundaries on `std::panic::catch_unwind`, so one boundary works
on JS, on native, and on wasm built with unwinding. `unwind` becomes the default once implemented, matching Cargo, because unmodified
crates may rely on it; `abort` is the smaller option. The target spec says `abort` until then. For tests, `wasm32-unknown-unknown` built
with `-Cpanic=unwind` and build-std does catch panics under Node **[V]**, so it can be a 32-bit oracle for unwinding.

Why this matters, from [evidence/panic](evidence/panic/) **[V]**: after an abort-mode panic that held a `RefCell` borrow, every later use of it
fails, while natively the same state survives. Dioxus 0.7.10 calls `catch_unwind` around rendering, which shows the error boundary
natively but traps on a `panic=abort` wasm build.

**JS imports and exports.** A proc macro writes ordinary `extern "C"` items whose `#[link_name]` carries a versioned
descriptor, such as `"js/1:method:./chart.js#Chart.update"`. rustc accepts these names, and tool attributes can be injected
with `-Zcrate-attr=register_tool(..)` **[V]**. This replaces the spike's `link_section` markers. `&str` in foreign signatures
triggers `improper_ctypes`, which the macro silences.

| Boundary type | JS | Crossing to wasm |
|---|---|---|
| ≤32-bit ints, floats, `bool` | number, boolean | by value |
| `i64`, `u64` | bigint | by value |
| `&str`, `String` | string, converted by the glue | copied |
| `JsString` | the JS string itself, never converted | handle table |
| `&[scalar]`, `Vec<scalar>` | typed-array view | copied; borrowed without copying only during one call |
| `Option<B>`, `Result<B, E>` | `B \| null`, throws | tag and value |
| `JsValue` | any value | handle table |
| `#[wasm_bindgen]` struct | an object of its class, methods only ([EXPORTS.md](EXPORTS.md)) | opaque handle, or copied if every field is a boundary type |

**Direction.** The program is Rust and calls JS. JS calls Rust through the entry point and callbacks, and through
libraries exported for JS callers ([EXPORTS.md](EXPORTS.md), built 2026-11-27; needed for hoisting JS libraries). A foreign signature picks the type: `&str`/`String` convert at the call, `JsString` does not.
`String` and `JsString` are never the same type, so using one as the other's map key needs a written conversion. `js-sys`
already defines `JsString == str`, which converts (lossily) inside the comparison.
Values arriving from JS, including import results and callback arguments, are checked against the declared type. Converting
a `JsString` with a lone surrogate to `String` gives U+FFFD; a checked conversion is offered too.

**JS types.** Reuse `js-sys` and `web-sys` (MIT OR Apache-2.0, 1,726 generated web API files **[V]**) rather than writing our
own. They cannot run as they are: `wasm-bindgen`'s `JsValue` is a `u32` index into a table of JS values, and its macro emits
imports and custom sections for the `wasm-bindgen` CLI **[V]**. The plan is to supply our own `wasm-bindgen` crate through
`[patch.crates-io]`, with the same public API and a macro that emits the descriptors above, and to compile `js-sys` and `web-sys`
on top of it unmodified. `JsValue` is then the JS value itself. Unproven: they use a few `wasm_bindgen::__rt` and `sys` internals, so
the replacement has to track versions, which upstream releases in lockstep.

**The wasm rule.** A crate-level split may expose only monomorphic functions over boundary types. No references, generics,
`dyn` or closures cross, except a `JsFunction` handle. Both sides use the same 32-bit layout, so the descriptors from section
3.5 double as the marshalling code. Because scalar blocks are typed arrays, a block can also be a view over a
wasm memory. Memory growth detaches such views, so they may not outlive the call.

### 6.1 Checks and other extra code

Rust-shaped bulk comes from several sources, and only the first is safety checks. Release builds (`-O`), counted in
MIR with inlining on and measured per element **[V]** ([checks.rs](evidence/bench/checks.rs), [checks.js](evidence/bench/checks.js)):

| Code | Checks left | V8 | JSC |
|---|---|---|---|
| hand-written JS loop | none | 0.58 ns | 0.78 ns |
| `for` or iterator over a slice | none in the caller's body | 0.62 ns | 0.68 ns |
| `items[i]` twice per pass | 2 bounds | 1.16 ns | 0.76 ns |
| the same in a debug build | 2 bounds, 2 overflow | 1.41 ns | 1.59 ns |

* **Kept in every build:** bounds, division by zero, `str` boundary, `unwrap`, `RefCell`. Each is one line,
  `if (i >= xs.n) $oob(i, xs.n, loc)`. JS answers a bad index with `undefined`, which travels and fails somewhere else.
* **Debug builds only, as in rustc:** overflow checks. Release wraps with `| 0` or `>>> 0`.
* **Deduplicated:** a repeated check on the same index and length, as in the third row, is emitted once.
* **Removed:** UB precondition checks in std (release), and **drop glue with no observable effect**. JS has a garbage
  collector, so dropping a `Vec<Point>` can compile to nothing. A drop is observable if it reaches a user `Drop` impl, an `Rc`
  or `Arc` count, a lock or borrow guard, or a pooled byte block.
* **Shrunk:** panic messages and locations. Locations live in one table that can be stripped. Panic paths must not pull in
  `core::fmt` unless the program formats anyway. Built: rustc's own `-Zlocation-detail=none` (or `=line`, `=file`, ...,
  passed in `LIMONITE_RUSTFLAGS`) leaves the locations out as the native build does: a panic prints `<redacted>:0:0`
  and `Location::caller()` says so. About 2% of a Lazuli app, brotli (docs/agents/COMPILER-SIZE.log.md, round 3).
  The paths in locations (and `file!()`) are Cargo's trim-paths ones (`object` scope, as a native release build with
  it gives): the workspace's files relative to it, a dependency's `/cargo/deps/<name>-<version>/..` or
  `/cargo/registry/<hash>/<name>-<version>/..`, so a shipped bundle carries nothing of the machine it was built on.
  Flags for rustc: the caller's `RUSTFLAGS` (or `CARGO_ENCODED_RUSTFLAGS`) as cargo takes them, and
  `LIMONITE_RUSTFLAGS` for the JS build only.
* **No unchecked mode.** Outside `unsafe`, JS already prevents memory corruption, except in pooled byte arenas (3.6), where
  a missing bounds check would let one string read another's bytes. That is a leak like Heartbleed, so checks on arena
  blocks are security-relevant, and arena blocks are zeroed on reuse.
* **Added at the boundary:** exported functions validate their arguments' types, because JS callers are not type-checked.
  `--trust-boundary` turns this off for callers generated from our `.d.ts`.

## 7. Architecture

```
rustc MIR ──► JIR (typed, per item) ──► object file = serialized JIR
                                             │  link: merge, DCE, zombies, optimize
                                             ▼
                               structured JS AST ──► .js + .map + .d.ts
```

* Follows `rustc_codegen_cranelift`'s structure: `CodegenBackend` over `rustc_codegen_ssa::base::codegen_crate`, one
  module each for base, value/place, constants, abi, intrinsics, vtables, unsizing, discriminants and the allocator shim.
* **Objects hold JIR, not text.** Duplicate instances merge by stable instance hash and either copy is taken, so flags
  never have to match across crates and whole-program passes run at link. Those passes are: passing `&scalar` by value (licensed by
  A8, skipped when the address is observed), pair lowering, borrow forwarding (`&mut node.next` then a write becomes
  `node.next = …`), inlining, and fusing temporaries into expressions.
* **Structuring** uses the dominator-tree algorithm from Ramsey's "Beyond Relooper", with a dispatch loop for irreducible graphs.
* **Sysroot** is `core`, `alloc` and `std`, built by this backend from `rust-src` plus a small overlay: `RawVec`,
  `Box::new`, `Vec` shifting, the std `HashMap` hasher (its algorithm is unspecified), and platform functions.
  Every overlay patch is optional: the full test suite must also pass without it. User crates are never patched.
* **Size gates:** each test records raw and gzipped bytes, and a regression fails CI.

### 7.1 What may differ from std

Crates are written against std's documentation, so that is the line.

1. **std types keep everything std documents**, including resource and security promises (capacity, HashDoS resistance), not only results.
2. Where std says something is unspecified (hash order, number of comparisons), a replacement may differ, but only if it is
   tested against the original and can be turned off. The current replacements cannot be turned off; that is a debt.
3. Anything with different rules is a **separate, named type** (`JsMap`, `JsString`). Nothing is swapped in behind a std name.
4. What cannot be supported must fail loudly, never answer wrongly.

[tests/contracts.rs](tests/contracts.rs) checks documented promises directly. Inspecting a crate's source cannot decide whether it relies on an
unspecified detail; running the crate's own tests can show it.

## 8. Target and toolchain

* Pinned to `nightly-2026-11-24` (rustc 1.102), the nightly cg_clif HEAD pins. Hidden behind our CLI, as rust-gpu does.
* **A custom `target_arch` is impossible today.** rustc requires `is_like_wasm` to agree with the arch, and an unknown arch
  ICEs with "no lowering implemented for js" in `adjust_for_foreign_abi` **[V]**. We use
  [targets/wasm32-unknown-js.json](targets/wasm32-unknown-js.json): `arch = wasm32`, `os = js`.
* With it, `core` and `alloc` type-check untouched **[V]**. `std` stops at name resolution, where the only missing function is
  `sys::random::fill_bytes` **[V]**; type errors past that point have not been seen. This was `cargo check`, so it says
  nothing about codegen.
* A separate `os` matters: crates treat `wasm32` + `os = unknown` as "wasm-bindgen is present", which would be wrong here.
  **Open again:** with our own `wasm-bindgen` (section 6), that belief could be made true, and `os = unknown` would
  turn on existing web support in other crates. Decide once the replacement works.
  The cost is that crates which list supported targets explicitly (`getrandom`, for example) need a custom backend.
* Custom target specs need `-Zunstable-options`, or cargo's `-Zjson-target-spec`.

## 9. Known gaps

| | Gap | Behavior |
|---|---|---|
| K1 | leaving a reference's own object when its container is unknown (A2, A11 across functions) | throws |
| K2 | address of a bare reference taken before its block has an address (A12 across functions) | the block adopts the address; conflicting claims throw |
| K3 | viewing one `UnsafeCell` aggregate at two incompatible types at once | undefined; debug builds try to detect it |
| K4 | threads, SIMD, inline asm, `f16`/`f128` | zombie, or reported unsupported |
| K5 | recursion deeper than the JS stack | `RangeError`, poisons |
| K6 | bitwise float NaN payloads | may be canonicalized by the engine |

K2 is the weakest point: "adopt" is designed but unproven, and 32-bit synthetic addresses limit how sparsely they can
be spread.

## 10. Why not fork the spike

Its license is MIT, so forking is possible. But sections 3, 4 and 5 replace its value model, and that model is threaded
through `value.rs`, `ptr.rs`, `rvalue.rs`, `constant.rs`, `alloc_support.rs`, the shim of about 75 helpers and the linker's text format. What would survive is the JS printer, source maps and naming, and those are the easy part.

**License caution.** Its `structurizer` crate describes itself as "a port of the relooper js_of_ocaml uses". js_of_ocaml
is, to our knowledge, LGPL-family, so a port may not be plain MIT. Do not copy that crate, or let agents read it while writing
ours, until this is checked. Other files can be consulted with attribution.

## 11. Prototype: scope and gates

**Status:** a first prototype exists. [PROTOTYPE.md](PROTOTYPE.md) lists its results and where it differs from this document.

`no_std` core only first, then a hand-written mini `Vec`, then `alloc`. The harness comes first, since nothing counts until
it runs automatically.

1. Every test in [TORTURE.md](TORTURE.md) matches the oracle.
2. All 20 Miri-derived tests match, or trap where the table in 3.1 says so.
3. The spike's `store.rs` runs at ≤5x Melange's time (it is at 60x) and ≤4x its gzipped size (it is at 16.5x minified).
4. `SipHash` ≤ 30 ns per round, and a `hashbrown` group probe ≤ 5 ns, on both engines.
5. A reader can match the JS of a 30-line Rust function to its source without help.

**Reconsider the model** if: gate 3 misses by 2x after the overlay, or more than 10% of a typical crate's hot accesses go
through `BytePtr` or mixed blocks, or K2 is hit by a real crate.

### Oracle

Compile each test with LLVM for `wasm32-wasip1`, run it under Node's WASI (verified working, with 4-byte `usize` **[V]**), and compare stdout,
exit status and panic message with the JS run. The native host is not the oracle: `usize` is 64 bits there, so layouts,
hashes and overflow differ. Programs must also be Miri-clean on `i686-unknown-linux-gnu` (Miri cannot run `cargo test` on
`wasm32-wasip1` **[V]**), because the contract in 3.1 only covers programs without UB.

Hold-out tests live outside the repo given to agents. Rustlantis and real crate suites (`regex`, `serde_json`, `num`)
start after gate 2.
