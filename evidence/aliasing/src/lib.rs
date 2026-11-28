// Each test is a program the JS value model would MISCOMPILE (or at least has to think about).
// If Miri rejects it, the model is licensed to ignore it. If Miri accepts it, the model must handle it.
#![allow(unused)]
use std::mem::*; use std::ptr;
#[derive(Debug,PartialEq)] struct P{x:i32,y:i32}
// A1: whole-place assign through the owner, then read through an older raw ptr to the aggregate FIELD.
#[test] fn a1_parent_assign_then_child_raw(){ struct S{p:P} let mut s=S{p:P{x:1,y:2}}; let c=&raw mut s.p; s.p=P{x:3,y:4}; unsafe{assert_eq!((*c).x,3)} }
// A2: ref to element, cast raw, step to neighbour.
#[test] fn a2_elem_ref_to_neighbour(){ let v=[P{x:1,y:2},P{x:3,y:4}]; let p=&v[0] as *const P; unsafe{assert_eq!((*p.add(1)).x,3)} }
// A3: same but via slice.as_ptr()
#[test] fn a3_slice_ptr_neighbour(){ let v=[P{x:1,y:2},P{x:3,y:4}]; let p=v.as_ptr(); unsafe{assert_eq!((*p.add(1)).x,3)} }
// A4: &mut held, place replaced through raw sibling, &mut read.
#[test] fn a4_mut_ref_after_raw_write(){ let mut v=vec![P{x:1,y:2}]; let p=v.as_mut_ptr(); let r=unsafe{&mut *p}; unsafe{ptr::write(p,P{x:9,y:9})} assert_eq!(r.x,9) }
// A5: raw field pointer survives whole-place ptr::write through sibling raw.
#[test] fn a5_raw_field_after_raw_whole_write(){ let mut v=vec![P{x:1,y:2}]; let p=v.as_mut_ptr(); let f=unsafe{&raw mut (*p).x}; unsafe{ptr::write(p,P{x:9,y:9}); assert_eq!(*f,9)} }
// A6: bitwise dup of a non-Copy, mutate original, read dup.
#[test] fn a6_dup_then_mutate(){ let mut a=P{x:1,y:2}; let d=unsafe{ptr::read(&a)}; a.x=7; assert_eq!(d.x,1) }
// A7: whole write through raw from &mut (no container known), read through owner.
#[test] fn a7_write_via_ref_raw(){ let mut a=P{x:1,y:2}; let r=&mut a; unsafe{ptr::write(r as *mut P,P{x:5,y:6})} assert_eq!(a.x,5) }
// A8: shared ref to Copy scalar kept while... value frozen: by-value passing of &i32 is ok iff no one can see mutation.
#[test] fn a8_shared_ref_then_write_raw(){ let mut a=1i32; let p=&raw mut a; let r=unsafe{&*p}; unsafe{*p=2} assert_eq!(*r,2) }
// A9: same, raw write but ref not used after: fine.
#[test] fn a9_shared_ref_dead(){ let mut a=1i32; let p=&raw mut a; let r=unsafe{&*p}; let k=*r; unsafe{*p=2} assert_eq!(k,1) }
// A10: container_of
#[test] fn a10_container_of(){ let mut s=P{x:1,y:2}; let p=&raw mut s; let y=unsafe{&raw mut (*p).y}; let back=unsafe{(y as *mut u8).sub(offset_of!(P,y)) as *mut P}; unsafe{(*back).x=8; assert_eq!((*p).x,8)} }
// A11: container_of from a REFERENCE to the field
#[test] fn a11_container_of_ref(){ let s=P{x:1,y:2}; let y=&s.y; let back=unsafe{(y as *const i32 as *const u8).sub(offset_of!(P,y)) as *const P}; unsafe{assert_eq!((*back).x,1)} }
// A12: address equality between &v[i] and as_ptr().add(i)
#[test] fn a12_addr_eq(){ let v=vec![P{x:1,y:2},P{x:3,y:4}]; assert_eq!(&v[1] as *const P as usize, unsafe{v.as_ptr().add(1)} as usize) }
// A13: &Cell-style shared mutation seen through two aliases
#[test] fn a13_cell_aggregate(){ use std::cell::UnsafeCell; let c=UnsafeCell::new(P{x:1,y:2}); let (a,b)=(&c,&c); unsafe{ptr::write(a.get(),P{x:4,y:4}); assert_eq!((*b.get()).x,4)} }
// A14: &UnsafeCell<P> ref-derived inner &P across write (must be UB)
#[test] fn a14_inner_ref_across_cell_write(){ use std::cell::UnsafeCell; let c=UnsafeCell::new(P{x:1,y:2}); let r=unsafe{&*c.get()}; unsafe{ptr::write(c.get(),P{x:4,y:4})} assert_eq!(r.x,4) }
// A15: in-place Vec<T>->Vec<U> retype
#[test] fn a15_retype(){ let v=vec![P{x:1,y:2}]; let mut v=ManuallyDrop::new(v); let w=unsafe{Vec::from_raw_parts(v.as_mut_ptr() as *mut [i32;2],v.len(),v.capacity())}; assert_eq!(w[0][0]+w[0][1],3) }
// A16: memcpy as bytes of a pointer-bearing struct
#[test] fn a16_bytes_memcpy_ptrs(){ struct B{s:&'static str,n:u32} let a=B{s:"hi",n:3}; let mut d=MaybeUninit::<B>::uninit(); unsafe{ptr::copy_nonoverlapping(&raw const a as *const u8,d.as_mut_ptr() as *mut u8,size_of::<B>()); assert_eq!(d.assume_init().s,"hi")} }
// A17: tagged pointer via map_addr
#[test] fn a17_tagged(){ let b=Box::into_raw(Box::new(5u32)); let t=b.map_addr(|a|a|1); assert_eq!(t.addr()&1,1); unsafe{assert_eq!(*t.map_addr(|a|a&!1),5); drop(Box::from_raw(b))} }
// A18: move out of field, reassign, moved value must be unaffected
#[test] fn a18_move_reassign(){ struct S{p:P} let mut s=S{p:P{x:1,y:2}}; let m=s.p; s.p=P{x:3,y:4}; s.p.x=10; assert_eq!(m.x,1) }
// A19: unaligned word read from byte buffer
#[test] fn a19_unaligned(){ let b=[1u8,2,3,4,5]; let v=unsafe{ptr::read_unaligned(b.as_ptr().add(1) as *const u32)}; assert_eq!(v,u32::from_le_bytes([2,3,4,5])) }
// A20: enum payload ref while discriminant rewritten through raw sibling
#[test] fn a20_enum_overwrite(){ let mut e=Some(P{x:1,y:2}); let p=&raw mut e; unsafe{ if let Some(q)=&mut *p { q.x=5 } ptr::write(p,None); assert!((*p).is_none()) } }
