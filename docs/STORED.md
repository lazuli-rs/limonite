# References stored in memory, and their addresses

Status: built 2026-12-01, as B (below): rt.js `$slot`, `$slotted`, `$slotIn` and the slice iterator's
`nextSlot`, for the types refaddr.rs `Plan::addressed` names (and types holding one in a field, cg.rs `addressed`).
Its tests: `tests/addr_stored.rs`, `addr_storedfields.rs`, `t23_arena_graph.rs`. Proposed the same day: What docs/ADDRESSES.md and docs/REFERENCES.md leave ("Left out"): a reference kept in
memory (a struct field, a `Vec<&T>`, a `Cell<Option<&T>>`) and read back before its address is taken. This note says
what breaks, three ways to fix it, and which one to take.

## The problem

Two kinds, with different symptoms.

**References to objects, silent.** A reference to a struct (or any value kept as a JS object) is the object itself.
The analysis of docs/ADDRESSES.md gives such a reference a pointer beside it (`Elem(b, i)`, where it sits) as long as
it can follow it: through locals, calls, returns, iterators, function pointers and `dyn` methods. It can't follow
memory. A reference stored and read back is the bare object again, and its address is the object's own, unrelated
to the array it sits in (rt.js `$addrOf`: a made-up address, unless the runtime happened to give that object's slot
an address before, `slotOf`). Silent:

* `pending/addr_stored.rs`: `let refs: Vec<&P> = vec![&ps[2], &ps[1]]`, then each one's offset from `ps.as_ptr()`
  divided by `size_of::<P>()`: natively `2 1`, in JS `18 276`.
* `pending/t23_arena_graph.rs`: a typed_arena-style arena handing out `&'a Node`, graph edges kept in
  `Cell<Option<&'a Node>>` and `RefCell<Vec<&'a Node>>`, nodes found again by address (which chunk, which slot) and
  kept in pointer-keyed sets. Every address-derived answer differs. Arenas of `&'a T` are a common Rust pattern
  (typed_arena, bumpalo, compilers' and graph code's node arenas).

**References to plain values, loud.** A stored `&u32` (or `Option<&u32>`) is the value; its address is a `Copied`,
which the runtime refuses to compare or turn into a number (docs/REFERENCES.md). `t09`'s `Option<&u32>` transmuted
to a pointer and `t11`'s `ptr::eq` against a shared `as_slice` stop with that error. Loud, as the design wants; making
them work would put every `&u32` of the program in pointer form, too high a cost for a rare need. Out of scope here.

## What we want

* A reference to an object that sits in an array, or in a field, has that place's address however it reached the
  address site: kept in memory, a container, a `Cell`, and read back.
* Programs that never take such an address get byte-for-byte today's output.
* What still can't be known stays as it is today, and is listed.

## A: pointer form per type

For a struct `P` whose references are stored in memory and whose addresses are used somewhere (both found in the
discover pass, whole program), every `&P` and `&mut P` in the program is a pointer, as `*const P` already is: an
`Elem` for an element, a `SubField` for a field, the object for a value of its own (a local, a `Box`'s contents).
rep.rs gives `&P` the raw pointer's kind; a read through it is `r.$v`.

Complete for those types: wherever the reference goes, it carries its place. But it changes the representation of
every `&P` in the program, std's generic code for it included (`Option<&P>`, `Vec<&P>`, `HashMap<&P, _>`, `Ord for
&P`), and each read through one becomes a getter call: a broad change, with a speed cost in the code that walks such
references (a graph search over `&Node` edges is exactly that code).

## B: where an object sits, recorded when a reference is made

Keep the representation. Record the place instead, when a reference to an object is made from it, and look it up
when the bare object's address is asked for. The runtime does half of this today: `slotOf` records an object's slot
when an element pointer's address is taken, and `$addrOf` of the bare object then gives that slot's address
(checking that the object is still there). The change is to record it earlier, at the sites that turn a place into a
reference:

* a reference made from an element pointer (`&*p` with `p` an `Elem`: std's slice and `Vec` indexing, iterators, an
  arena's `&*chunk.as_ptr().add(i)`) and from an indexed place (`&ps[2]`): `slotOf.set(object, [array, index])`;
* a reference to an object kept as a field (`&s.node`): its owner and offset, as rt.js `fieldOf` already does for
  array fields (`$inField`, docs/ADDRESSES.md);
* the runtime's own shortcuts that hand out element references (the Vec overlay's `get`, `first`, `last`, iteration:
  shims.rs) record the same, when the element's class asks for it.

Only for the struct types whose references' addresses are used (the discover pass's seeds, by pointee type) and only
in programs that use addresses (`Plan::addrs`): the backend marks those classes (`C.$slots`), and every other program
and type compiles as today. The lookup checks that the object is still at its recorded place: in safe Rust a value
can't move while a reference to it lives, so the check fails only after unsafe moves, and then the answer is today's.

What it leaves: a reference to an element made where no site records it (made by JS, through an export or import),
and an object moved by unsafe code while referenced. Both are as today.

## C: refuse instead

For the same types, refuse the address of a bare object whose place is unknown (a loud error, as `Copied` is for plain
values), rather than give a made-up one. Cheap, but it breaks what works today: a reference to a value of its own
(`Box<Node>`s kept in a `Vec<&Node>`) has the right address now, and the runtime can't tell it from an element whose
place it never learned.

## Take B

It fixes both tests, changes nothing for programs and types that don't need it, and extends what the runtime already
does (`slotOf`, `fieldOf`) rather than adding a representation. A is the complete answer for the types it covers, and
worth revisiting if a crate in the survey turns out to need a case B can't record. C is a fallback if B's cost
surprises.

## Building it

1. The seeds by pointee type: the struct types whose references' or raw pointers' addresses the program takes (the
   discover pass's existing seeds, refaddr.rs), when `Plan::addrs`; their classes get `$slots` (module.rs).
2. The backend's sites: a reference to an object made from an element pointer or an indexed place records its slot
   (rt.js `$slotted(p)`, `$slot(b, i)`); one to an object field, its owner (as `$inField`).
3. The runtime's shortcuts (shims.rs's element references): record when the element's class has `$slots`.
4. `$addrOf` of a bare object: the recorded field place first, then the slot, as now.
5. `addr_stored` and `t23` move to tests/ when they agree; the harness, the survey (petgraph, slab, indexmap: crates
   with references into their storage), and Lazuli's examples byte for byte: B should change no program that doesn't
   take such addresses.
