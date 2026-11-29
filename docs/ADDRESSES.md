# Addresses inside arrays and structs

Status: design, 2026-11-28, decided with the user: `Elem` pointers beside references, function pointers and `dyn`
methods included; cost measured afterwards. Nothing here is built yet. ROADMAP.md lists it first under Correctness ("the address of
an object that is an array's element"); `pending/objaddr.rs` is its first test.

## The problem

Natively, an element's address is the array's start plus its index times the element's size, and a field's address
is its struct's address plus the field's offset. Rust code relies on that: slab's `key_of` divides an element's
offset from the storage's start by `size_of::<Entry<T>>()`, and arenas, intrusive lists and `offset_of!`-style code do
the same arithmetic.

In the JS output, addresses are made up when first asked for (rt.js `$addrOf`). Some agree with the layout and some
don't. Probes, as `(p - start) / size_of::<T>()` for element 2 (natively 2 for every row):

| element | through `as_ptr().add(2)` | through `&v[2]` | why |
|---|---|---|---|
| `u32`, `u64`, `char`, `u128` | 2 | 2 | a typed array (or a 16-byte stride that happens to fit `u128`) |
| `Option<u32>` | 4 | 4 | a JS array: elements are 16 apart, the element is 8 bytes |
| `bool` | 32 | 32 | a JS array, 16 apart, the element is 1 byte |
| `(u32, u32)`, a struct, `String`, `Box<u32>` | garbage | garbage | an element that is an object takes the object's own address |

And in a struct `S { a: u32, b: u64, c: (u8, u8) }` (16 bytes), the fields' offsets come out as 392, 396 and 2064
instead of 8, 0 and 12: a field's address (`FieldRef`) is its owner's address plus a hash of the field's name. Two
references to object elements also compare in the wrong order (`&ss[2] as *const S > &ss[0] as *const S` is false).

All of these are silent. What is already loud and stays so: `offset_from` between two bare references to object
elements ("pointer difference between unrelated pointers"), the address of a reference to a plain value the backend
didn't follow (`Copied`, docs/REFERENCES.md), and the address of a zero-sized value (`ZstAddr`). What is already right:
typed arrays, raw bytes (`BlkPtr`), and pointer arithmetic that never becomes a number (`offset_from` within one
array compares indices).

Four causes:

1. **Stride.** An element of a JS array (anything but a typed array) is placed 16 bytes after the one before,
   whatever its size.
2. **Object elements.** `$addrOf(Elem(b, i))` with an object at `b[i]` gives the object's own address, unrelated to
   `b`'s.
3. **References to objects.** A reference to an object is the object itself (rep.rs: such a `&T` is the object), so a
   reference to an element doesn't know which array, or which slot, it came from.
4. **Fields.** `FieldRef(o, k)` addresses are a hash of `k` past `o`'s address, not the field's offset.

## What we want

* An element's address is its array's start plus index times `size_of::<T>()`, and a field's is its owner's address
  plus its offset from rustc's layout, wherever the backend can see both ends: through `as_ptr`, indexing,
  iterators, and references to elements and fields, within a function and across calls.
* Through function pointers and `dyn` methods too: the program's every function made into a pointer of a type, and
  every implementation of a `dyn`'s method, is known, so they can share one form.
* Where it can't (a reference to an object that crossed something the analysis doesn't follow: an export, a JS
  import, memory), the program stops loudly rather than compute a wrong number, as far as the runtime can tell (see
  "Left out").
* A program that never turns such a pointer into a number or orders two of them gets byte-for-byte the output it
  gets today.

## The design

**Sizes at the address sites.** Every operation that turns a pointer into a number or orders two pointers (cg.rs's
casts to an integer, `PointerExposeProvenance`, `$pcmp`; intrinsics.rs already passes the size to `$psub`) knows
the pointee type, so it can pass `size_of` of it: `$addrOf(p, size)`. For an `Elem` into a JS array, the runtime
records the array's stride on first use (a WeakMap, like `viewOf`), reserves `len * stride` for it, and gives
element `i` the address `start + i * stride`. A later use with another size (a pointer cast to another type before
it became a number) is loud, never a second stride. `$fromExposed` and `$addrLow` use the recorded stride instead of 16.

**Object elements.** `$addrOf(Elem(b, i))` with an object at `b[i]` gives the slot's address (the rule above), not
the object's own. The runtime records which objects it has given a slot address (a WeakMap, object → slot), so that
the address of the same object reached bare (cause 3) can be refused loudly instead of answered with its own
address: "the address of an array's element, reached through a reference the backend did not follow".

**References to objects whose address is used: a pointer beside them.** This is docs/REFERENCES.md's machinery
(refaddr.rs: seeds, edges, the whole-program plan, `consistent_place`), today limited to references to plain
values (`refval`), extended to references to objects. For such a reference whose address is used, the side pointer is
where the object sits: `Elem(b, i)` for `&v[i]` or an iterator's item (the `nextPtr` overlays exist), the object
itself when it is a standalone value (a local, a `Box`'s contents). Parameters and returns take the pointer form the
plan gives them, as for plain values.

**Function pointers and `dyn` methods: one form per signature.** Today an instance made into a function pointer, or
a `dyn`'s method, keeps value form (refaddr.rs `escapes`), so its callers need not be known. Instead, every instance
made into a function pointer of one type (after erasing lifetimes) is a member of that type's group, and every
implementation of one trait method for a type made into a `dyn` is a member of that method's group. A group's
parameter (or return) takes pointer form if any member's needs it and every call through the group can give it;
each member, and each call through a pointer of that type or through that `dyn` method, uses the group's form. This
applies to references to plain values too, so `pending/loud/refaddr_fnptr.rs` and `refaddr_dyn.rs` get their
answers instead of their refusals. The cost: every member pays the pointer form (an `Elem` per call) when one needs
it. Decided to accept, and to measure.

**Fields.** A field's pointer gets its byte offset from rustc's layout, and its address is its owner's address plus
that offset. Struct classes already carry `$offs` (offset → field) where byte arithmetic needs them; the reverse
(field → offset) is emitted the same way, only for the types whose fields' addresses are taken. With side pointers,
`&(*p).f` for a `p` that sits in an array is `p`'s slot address plus the offset, which is what `consistent_place`
waits for: with this, fields reached through a pointer or an index get pointers too, and that restriction goes.

## Building it, step by step

1. **Tests first** (`pending/addr_elems.rs`, `addr_fields.rs`, `addr_calls.rs`, with `objaddr.rs`). The probes above as `pending/` programs that must print what the native build prints, plus
   `pending/loud/` programs for what stays refused. The existing tests and Lazuli's outputs must not change.
2. **Stride and object elements** (runtime, plus the sizes at the address sites): the `as_ptr().add(i)` column above
   comes right, for every element kind.
3. **Field offsets**: the `fields` probe comes right for a struct that is a local.
4. **Side pointers for references to objects** (refaddr.rs): the `&v[i]` column, the ordering probe, and slab's
   `key_of` over its `Entry` objects; `consistent_place` relaxed for fields reached through pointers and indices.
5. **Function pointers and `dyn` methods**: the groups above, for plain values and objects.
6. **Loud where not followed**: the slot map, and its `pending/loud/` tests.
7. The survey's two slab entries (`key_of_layout_optimizable`, `key_of_tagged`) and the ROADMAP item.

Each step: the harness (all of tests/, programs/, jscrates/), `pending/`, port's tests, Lazuli's examples
byte-for-byte, and the survey for the crates that take addresses (slab, once_cell, and the full survey at the end).

## Cost

Step 2 adds an argument to address sites, which are rare in ordinary code, and changes `$addrOf`'s `Elem` branch.
Address-keyed maps (`ptr as usize` as an identity key) keep working: a standalone object keeps its own address.
Step 4 costs what docs/REFERENCES.md's work costs: nothing for programs whose plan is empty, which is almost all.

## Risks

* **Growing arrays.** A `Vec`'s JS array grows in place, past the range reserved for it. Natively a reallocation moves
  the elements to a new address, and old pointers are dead. Here the array keeps its start, so addresses past the
  reserved range could meet another allocation's. Reserving by capacity, and a new range when the array outgrows it
  (its elements' addresses change, as natively), keeps them apart.
* **Moves.** An object moved to another slot (`swap`, `sort`) is at a new address natively. The slot rule gives that
  (the address is the slot's), but the slot map could hold the old slot. It is used only to refuse, never to answer.
* **Forms disagreeing across calls**: as for plain values, one plan for the whole program, and `$refPtr` checks
  while the work is in progress.

## Left out, on purpose

* Exports and JS imports: their other side is JS code, which passes and takes plain objects.
* A bare reference to an object (one the analysis didn't follow) whose address the runtime has never given as a
  slot's: it keeps the object's own address. If that object actually sits in an array, and only bare references to
  it and its neighbours are compared or turned into numbers, the answer is still wrong, silently. The runtime can't
  tell an element from a standalone value without knowing where each object is stored, and keeping that up to date
  at every store would cost every program. What makes this rare: the analysis follows references through calls,
  returns, indexing, iterators, function pointers and `dyn` methods; it gives up only at exports and JS imports and
  at references stored in memory.
* References stored in memory and read back before their address is taken, as in docs/REFERENCES.md.
* Zero-sized values (`ZstAddr`).
