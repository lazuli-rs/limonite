# Addresses inside arrays and structs

Status: built, 2026-11-29 (steps 1–5 below; decided with the user: `Elem` pointers beside references, function
pointers and `dyn` methods included, cost measured afterwards). Its tests: `tests/objaddr.rs`, `addr_elems.rs`,
`addr_fields.rs`, `addr_calls.rs`, and `refaddr_fnptr.rs`/`refaddr_dyn.rs` (refused loudly before). `JS_OBJ_ADDR=0`
turns off its references to objects and fields; `JS_REF_REPORT=1` prints the plan, groups included.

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
the object's own. When the element is the struct itself (not a `Box` of one: the compiler passes a third argument
saying so, `addr_args`), the runtime records that slot address for the object (rt.js `slotOf`), and the same object
reached bare (cause 3) gives it from then on, so the two forms of one pointer agree (an address used as a key keeps
finding its entry). Moved to another slot, the object gets that slot's address the next time it is asked for there,
as natively a moved value is elsewhere. (The design had the bare form refused instead; answering keeps more programs
working, and the residual case below is the same either way.) `$peq` knows an element that is an object equals that
object.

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

**Fields.** A reference to a field whose address is used, and a raw pointer to one, is made from its owner's pointer:
`SubField(owner's pointer, key, offset, owner's size)` (rt.js), whose address is the owner's plus the field's offset
from rustc's layout (cg.rs `side_ptr`). The owner's pointer is the side pointer of the reference it was reached
through, an `Elem` for an element, or the local object; so `&(*p).f` for a `p` in an array is `p`'s slot address plus
the offset, and `consistent_place`'s restriction goes (kept for `JS_OBJ_ADDR=0`). A part that is the owner's value
itself (an enum kept as its payload alone, slab's `Occupied(t)`; a newtype kept as its field) is `SameAt(owner's
pointer, offset, size)`. To the rest of the runtime they are a `FieldRef` and a `Cell`; `container_of` steps back to
the owner's pointer. (The design had `$offs` tables on classes; offsets passed where the pointer is made need no
table, and change nothing in programs that take no such address.)

**What else it needed.**
* References kept in a field of a local struct or tuple and read back (`max_by_key` keeps the best element in a
  `KeyAndValue { key, value }`) are followed within the function (refaddr.rs `agg_fields`, cg.rs `field_ptrs`).
* A closure made into a function pointer is a member of the pointer's group by a wrapper: when the group passes
  pointers, the pointer is an arrow giving the closure their values (cg.rs `ClosureFnPointer`); such a group can't
  return pointers. A member in pointer form only because of its group keeps no pointer of its own.
* A pointer only compared with `==` needs no address for an object (`$peq` tells them apart), and a pointer read,
  written or borrowed through needs none at all.
* In std's own code (core, alloc, std, hashbrown: inlined into the program's functions or not, and expanded from
  its macros, `thread_local!`), only an address used there itself counts: turned into a number, ordered,
  `offset_from`, core's address methods. std passes and stores raw pointers everywhere, and following them changed
  programs that take no address.
* A pointer to an object given to one of std's functions (`copy_nonoverlapping`, `NonNull::new`) counts as unused
  unless the function is one of core's address methods; a pointer to a plain value still counts, as its `Copied`
  refuses to be compared.
* A field holding an array keeps the pointer it had, the array itself, which has conversions of its own
  (`$arrPtr`). In a program that uses an address outside std (refaddr.rs `Plan::addrs`), a pointer made to such a
  field or into it tells the runtime where the array sits, its owner's pointer and the field's offset (cg.rs
  `arr_field`, rt.js `$inField`), so its address and its elements' are the owner's plus the offset; so a reference to
  an element reached through a reference (`&(*s).xs[i]`) is followed like a field (`tests/addr_arrfield.rs`, found by
  fuzzing, 2026-11-29). A slot (`MaybeUninit<[T; N]>`) or a zero-sized value keeps the pointer it had, a zero-sized
  value's a made-up address.
* Two bugs in docs/REFERENCES.md's step 4: a closure called through `Fn*` (`rust-call`) gets its arguments as a tuple,
  so its callers weren't recorded (refaddr.rs `flat_args`); and `Option<&Option<u32>>` is a class, not null-or-value
  (cg.rs `ref_value`). And one in the optimizer: `x = new T(..); x.$v = y` became `x = y` for pointers too, whose
  `$v` is another place (js.rs `init_blank`).

## Building it, step by step

1. **Tests first** (done 2026-11-28: `addr_elems.rs`, `addr_fields.rs`, `addr_calls.rs`, with `objaddr.rs`).
2. **Stride and object elements** (done 2026-11-29): the `as_ptr().add(i)` column, for every element kind.
3. **Field offsets** (done 2026-11-29): `SubField`, `SameAt`; `addr_fields.rs`.
4. **Side pointers for references to objects** (done 2026-11-29): the `&v[i]` column, the ordering probe, slab's
   `key_of` over its `Entry` objects (`addr_calls.rs`).
5. **Function pointers and `dyn` methods** (done 2026-11-29): the groups, for plain values and objects.
6. Loud where not followed: replaced by the slot map's answering (above); what stays silent is under "Left out".
7. The survey's two slab entries and the ROADMAP item.

Each step: the harness (all of tests/, programs/, jscrates/), `pending/`, port's tests, Lazuli's examples
byte-for-byte, and the survey for the crates that take addresses (slab, once_cell, and the full survey at the end).

## Cost

Step 2 adds an argument to address sites, which are rare in ordinary code, and changes `$addrOf`'s `Elem` branch.
Address-keyed maps (`ptr as usize` as an identity key) keep working: a standalone object keeps its own address.
Step 4 costs what docs/REFERENCES.md's work costs: nothing for programs whose plan is empty, which is almost all.

## Risks

* **Growing arrays.** A `Vec`'s JS array grows in place, past the range reserved for it. Natively a reallocation moves
  the elements to a new address, and old pointers are dead. Here the array keeps its start, so addresses past the
  reserved range could meet another allocation's. Built: a range of twice the array's length when first placed (at
  least 16 elements, rt.js `arraySpan`), and an element asked for past it moves the array to a new range (`arrayBase`),
  as natively a growing Vec moves (`tests/addr_grow.rs`, 2026-11-29). Addresses given before then are the old range's,
  which natively are dead.
* **Moves.** An object moved to another slot (`swap`, `sort`) is at a new address natively. The slot rule gives that
  (the address is the slot's). The slot map records the slot (array, index), and a bare reference uses it only while
  the object is still there; moved, the object has its own address until its new slot's is asked for.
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
* References stored in memory and read back before their address is taken, as in docs/REFERENCES.md
  (`pending/addr_stored.rs`). Not seen in the survey. A fix: for a struct type whose stored references' addresses are
  used, every `&P` in the program in pointer form (rep.rs), at a cost only those types pay; a design of its own.
* Zero-sized values (`ZstAddr`).
