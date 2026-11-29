# References to plain values whose address is needed

Status: built, 2026-11-28 (steps 1–6 below). What it leaves: references stored in memory ("Left out"), zero-sized
values, and fields reached through a pointer or an index, which wait on objects' addresses (step 4; ROADMAP.md,
`pending/objaddr.rs`). `JS_REF_ADDR=0` turns it off; `JS_REF_REPORT=1` prints the plan.

## The problem

A reference to a plain value is the value itself in the JS output. "Plain" means a number, a `bool`, an `Option` of
one, a field-less enum, or a newtype or other one-field struct kept as its field. rep.rs's `RefVal` kind covers it:
`&T` where `T` is immutable (`Freeze`), not an object, and not a slot. It is cheap, it covers almost every `&u32` in
real code, and it is why `fn f(x: &u32)` compiles to `function f(x)` taking a number.

What it can't do is give that reference an address. Rust code sometimes turns a reference into a raw pointer and then
compares it, subtracts from it or stores it. Today:

* within one function, a reference made by `&place` and later cast to a raw pointer gets a side variable holding a
  real pointer to the place (cg.rs `addr_of`, decided per function at the end of `function`);
* in every other case the address is a `Copied`: a fresh cell holding a copy of the value. It still reads right, but
  it is not the place's address, so the runtime refuses to compare it with another pointer or turn it into a number
  (rt.js: "comparing the addresses of references to plain values is not supported", "taking the address of a
  reference to a plain value is not supported"). Loud, never silently wrong.

The cases that reach `Copied` are references that crossed a function boundary before their address was needed. The
3 surveyed tests that hit it:

* **slab** (`key_of_tagged`, `key_of_layout_optimizable`): `slab.key_of(&slab[0])`. `Index::index`
  returns `&T` into the slab's storage, which the test passes to `key_of`, which computes
  `present_element as *const T as usize - self.entries.as_ptr() as usize`. The reference came back from one call and
  went into another before its address was taken. (Its third, `key_of_zst`, listed with them, is about zero-sized
  values, whose addresses are deliberately not distinct (`ZstAddr`, PROTOTYPE.md): it stays as it is.)
* **once_cell** (`race::once_ref_set`): `OnceRef::set(&self, value: &'a T)` stores `value as *const T` in an
  `AtomicPtr` and compares it later. The reference arrived as an argument.

## What we want

* Those cases work: a reference to a plain value keeps an address wherever the program takes one.
* Every other reference stays the value itself, at today's size and speed. A program that never takes such an address
  gets byte-for-byte the output it gets today.
* Where the design can't follow a reference (below), the program fails as loudly as today: no silent wrong answers.

Not a goal: references stored in memory (a struct field, a `Vec<&u32>`, an `Option<&u32>` in a field) that later have
their address taken. They stay values. A program that does that keeps today's loud failure (see "Left out").

## The design

**Pointer form.** For a reference to a plain value, the backend already has a representation that carries an address:
`Ref`'s, a pointer object with `$v` (a `Cell` for a local, a `FieldRef` for a field, an `Elem` for an array element).
`&mut T` and references to slots use it today. The change is to use it, *per local and per function signature*, for
some `&T`s that are `RefVal` by type.

**Per local.** Within a function, a local of type `&T` (with `T` plain) is in pointer form when the function needs its
address, or passes it somewhere that does. Reading `*r` is then `r.$v`; making it, `r = &place`, gives the place's
pointer (the place becomes a cell if it is a local, as it does today when its address is taken). This generalizes
`addr_of`'s side variables, which are this for one case.

**Per signature.** For each function instance (monomorphized: each `Instance`), each parameter of type `&T` (plain
`T`) and the return value (if `&T`) is either value form, as today, or pointer form. A call site adapts:

* passing a pointer-form local to a value-form parameter: `r.$v`;
* passing a value-form local to a pointer-form parameter: the caller needs it in pointer form too (propagation,
  below). If it can't have one (it came from memory), the argument is a `Copied`, and today's loud failure stays
  where the address is used;
* returns: the same in reverse.

**Deciding.** A whole-program fixed point, computed in the pass that finds every function (`discover`, which already
gathers rcfree.rs's facts and the TypeId check's), then checked by each real pass as those are:

1. *Seeds*: a local of type `&T` whose address is taken: `r as *const T`, `&raw const *r`, or `addr_of!(*r)`. This is
   what `addr_of`'s `wanted` finds today, but for every local, arguments and call results included.
2. *Edges* the discover pass records for each function:
   * local `a` gets `b` (`a = b`, or `a = &*b` with the same type): if `a` needs pointer form, so does `b`;
   * parameter `i` of `f`: its local in `f`, both ways;
   * a call `x = g(.., a, ..)`: `a` and `g`'s parameter, and `x` and `g`'s return;
   * `return r`: `r` and the function's return.
3. Propagate "needs pointer form" along the edges until nothing changes. Each local and signature slot ends up value
   or pointer form, and every function instance has one signature for all its callers.

**Calls the edges can't see.** A function reached through a function pointer, a vtable (`dyn Trait`) or a closure
coerced to one keeps value form in every slot, so that all its callers agree without being known. Inside such a
function, a seeded local whose value came in through such a slot gets a `Copied`, as today, and fails loudly if its
address is compared. rustc tells us which instances escape like this: the reify casts and vtable entries the discover
pass meets.

## Cost

Only the locals and slots that end up in pointer form change, and they are rare in practice: they need an address
taken somewhere downstream. For a program with none, the output is today's. The discover pass already exists, so the
analysis costs one map per function, not a pass of its own. Size and speed are measured on Lazuli's counter and
TodoMVC as for the size work, and the survey's sizes (`survey/sizes.txt`): any growth there has to come from the
tests that needed it.

## Building it, step by step

Every step behind `JS_REF_ADDR=0` (off: today's behaviour) until it is on by default, each followed by the harness,
the full survey and Lazuli's checks.

1. **Tests first** (done 2026-11-28: `pending/refaddr_slab.rs`, `refaddr_onceref.rs`, `refaddr_calls.rs`, which fail
   loudly today; `pending/loud/refaddr_fnptr.rs` and `refaddr_dyn.rs`, which must keep failing loudly; and
   `tests/refvalues.rs`, ordinary references to plain values, in the default run). Harness programs for each shape, against native: the slab and once_cell shapes reduced to a few
   lines; an address taken from a parameter, from a call's result, two levels down a call chain, in a generic
   function, in a recursive one; `ptr::eq` of two references that came different ways to one place; a reference
   through a function pointer and a `dyn` method (must keep failing loudly, with the message checked); and a program
   with no such address (its output must not change).
2. **Facts** (done 2026-11-28: compiler/src/refaddr.rs). Each pass's functions record seeds, edges, untracked
   locals and escaping functions; `JS_REF_REPORT=1` prints the decision after the discover pass. The output is
   unchanged. What it showed:
   * the targets are found as designed: slab's `Index::index` return and `key_of`'s parameter, once_cell's `set`
     and `holds` (for `u32` and `&str`), and each call shape; the fn pointer and `dyn` cases come out "can't";
   * **`Option<&T>` has to be followed too.** `slab.get(3).unwrap()` and `v.iter().max()` pass the reference inside
     an `Option`, which this step counts as memory, so they come out "can't". `Option<&T>` is how std hands out
     references (`get`, `find`, `max`, an iterator's `next`), and it can hold a pointer form as well (null or a
     pointer): locals of type `Option<&T>` become nodes like references, with `Some(r)` and reading the payload as
     edges. Step 3 starts with it.
   * **std takes such addresses itself** (`<T as SliceContains>::slice_contains` casts its `&T`), so a program that
     takes none of its own can still see a few call sites change: `tests/refvalues.rs` reports that one. The
     measurements below decide whether that costs anything.
   * Lazuli: the counter and TodoMVC report only `slice_contains`; signals-js reports 6 seeds in its dev exports
     (DevTools support), reaching 144 functions, 15 of them "can't" (closures called through vtables), which
     fail loudly today if those addresses are compared.
3. **`Option<&T>` as a node, then locals in pointer form within one function** (done 2026-11-28, cg.rs
   `side_pointers`: as `addr_of` did, a reference keeps a pointer *beside* its value rather than in place of it, so
   every other use of the value is as it was; from where an address is taken back along copies, reborrows, `Some`,
   `None` (also as a null constant) and an Option's payload; a place borrowed so becomes a cell, one address for every
   borrow. `tests/refaddr_local.rs` passes; Lazuli's output is unchanged), replacing `addr_of`'s side variables with the general rule. The
   single-function cases pass; the rest is unchanged.
4. **Signatures and call sites** (done 2026-11-28): refaddr.rs `plan`, decided after the discover pass and checked
   by each pass after (a pass whose own functions change the plan is done again). A parameter passes the pointer
   only if every call in the program can (and the function doesn't escape); the callee reads the value from it once,
   on entry, after `$refPtr` checks it is a pointer (kept while this is new). A return passes the pointer only if the
   function's own can. What building it showed:
   * **The backend's own indexing** (`Vec`'s and slices' `index`, slices' `get`) and **the slice iterator's
     `next`/`next_back`** are overlays (shims.rs), so they had to give pointers themselves: an element is a place, so
     its pointer is that place (`new Elem(..)`), and the iterator has `nextPtr`. Without them neither slab's
     `get(k).unwrap()` nor `iter().max()` could work.
   * **A constant reference** (`&"false"`, `&b' '`) passed where a pointer is wanted: one cell per constant, made once
     per module (cg.rs `const_ptr`).
   * **A seed only where the address is used.** A reference made into a raw pointer that is only read through (std's
     `transmute_copy`, which `slice_contains` uses on `u8`s) needs no address: the value reads the same through a
     copy. Without this rule `contains(&b' ')` would pass a pointer instead of the number 32. With it, Lazuli's
     signals-js, counter and TodoMVC compile to byte-for-byte the same output as without this work.
   * `tests/refaddr_slab.rs`, `refaddr_onceref.rs` and `refaddr_calls.rs` pass and moved from pending/.
   * Found on the way, an older silent bug of the same kind for objects: `pending/objaddr.rs` (ROADMAP.md). An
     object's address in the output is its own, not its position in an array, so the address of a value inside an
     object that is an array's element doesn't agree with the array's. The full survey showed step 4 reaching it:
     slab's real `key_of` tests (over its `Entry` objects) went from a loud refusal to a wrong key, which slab's own
     check happened to catch. So a pointer is given only for places whose address agrees with the rest
     (refaddr.rs `consistent_place`): a local, a field of a local object, an array's element, a pointer as it stands,
     a constant, the indexing overlays; not a field reached through a pointer or an index, which stays refused
     loudly. slab's tests are back to that; once_cell's `once_ref_set` passes. Fixing objects' addresses (next) is
     what slab needs.
5. **Escaping instances** keep value form, with the loud failure inside them tested (done 2026-11-28, with step 4:
   refaddr.rs `escapes`). An instance reached by a fn pointer or a closure, a `dyn` method, an export, an overlay or
   a JS import keeps value form for its parameters and return, and an address taken from them is refused as before:
   `pending/loud/refaddr_fnptr.rs` and `refaddr_dyn.rs` check that it stays loud.
6. **The survey's entries** (done 2026-11-28): once_cell's `once_ref_set` entry is gone; slab's is split into
   `key_of_zst` (zero-sized values, which stay) and `key_of_layout_optimizable`/`key_of_tagged`, whose reason is now
   objects' addresses (step 4). The ROADMAP item is removed; objects' addresses have their own.

## Risks

* **Mismatched forms.** A caller and callee disagreeing on a slot's form is a silent wrong read: `x.$v` of a number is
  `undefined`. Guards: one decision per instance, used by every call site; the runtime check `$refPtr(x)` on
  pointer-form parameters while the work is in progress (cheap, removed at the end); and the tests above.
* **Places that must become cells.** A local whose reference goes out in pointer form must live in a cell for as long
  as the reference does. The backend already does this for `&mut` and for `addr_of`; the same rule applies.
* **Generic code is per instance**, so `fn f<T>(x: &T)` may be pointer form for `T = u32` and value form for
  `T = u8`. That's correct (they are different JS functions), but it means the decisions must use the instance,
  never the generic definition.
* **Interaction with the optimizer's passes** (copies, local_copies, the inliner): they see the lowered JS, where
  pointer form is already explicit (`.$v`), so they need no change. The size work's merged rounds are checked again by
  the survey.

## Left out, on purpose

* References stored in memory and read back before their address is taken: they stay values, and the address is
  still refused loudly. Covering them would need every field of type `&T` program-wide to agree on one form.
* Zero-sized values (`ZstAddr`): their addresses are deliberately not distinct (Rust doesn't promise it).

## What it opens

The facts describe where references to plain values flow. The same machinery, recording which places are reached
through a `&mut` or `*mut`, would let TypeIds be shared per place rather than only in programs that never write one
in place (see ROADMAP.md), and other copies of immutable aggregates be dropped where nothing writes through a pointer.
That is a separate step, with its own design.
