// Enums with an explicit repr, and plain structs, through arrays, casts and bytes (found by the torture tests, T13):
// an unsigned repr's discriminants in a signed typed array (255u8 read back as -1), a 64- or 128-bit repr's
// discriminant cast to its integer (a number where a BigInt was wanted), an array of structs transmuted to bytes
// (taken for references: their addresses), and read_unaligned of a struct (core's `Unaligned<T>` newtype)
use std::hint::black_box;
use std::mem::transmute;
#[derive(Debug, Clone, Copy, PartialEq)] #[repr(u8)] enum Op { A = 1, J = 0x80, H = 255 }
#[derive(Debug, Clone, Copy, PartialEq)] #[repr(u16)] enum P { X = 0xfffe, Y = 2 }
#[derive(Debug, Clone, Copy, PartialEq)] #[repr(u32)] enum W { One = 1, Big = 0xdead_beef, Max = u32::MAX }
#[derive(Debug, Clone, Copy, PartialEq)] #[repr(i8)] enum S { N = -2, Q = 3 }
#[derive(Debug, Clone, Copy, PartialEq)] #[repr(u64)] enum L { Small = 3, Mid = 0xdead_beef }
#[derive(Debug, Clone, Copy, PartialEq)] #[repr(i128)] enum Q { Neg = -5, Pos = 7 }
#[derive(Debug, Clone, Copy)] #[repr(u8)] enum Color { Red = 0, Blue = 2 }
#[derive(Debug, Clone, Copy)] #[repr(C)] struct Instr { op: Op, arg: u8, color: Color, flag: bool }
#[derive(Debug, Clone, Copy)] #[repr(C)] struct Pair { a: u16, b: i16 }

fn main() {
    let v = vec![Op::A, Op::J, Op::H]; println!("{:?} {} {}", v, v[1] as u8, v[2] as i32);
    let p = black_box([P::X, P::Y]); println!("{:?} {}", p, p[0] as u16);
    let a = black_box([W::One, W::Big, W::Max]); let w = a[1]; println!("{:?} {:?} {:#x} {} {}", a, w, w as u32, w as u64, a[2] as i64);
    let s = black_box([S::N, S::Q]); println!("{:?} {} {}", s, s[0] as i32, s[0] as u8);
    let l = black_box([L::Small, L::Mid, L::Small]); let x = l[1];
    println!("{:?} {:?} {:#x} {} {}", l, x, x as u64, x == L::Mid, x as u8);
    let q = black_box([Q::Neg, Q::Pos]);
    println!("{:?} {} {:#x} {}", q, q[0] as i128, q[0] as u128, q[1] as i64);
    println!("{:#x} {} {:?}", unsafe { transmute::<L, u64>(x) }, unsafe { transmute::<Q, i128>(q[0]) }, unsafe { transmute::<u64, L>(3) });

    let ins = [Instr { op: Op::A, arg: 9, color: Color::Blue, flag: true }, Instr { op: Op::H, arg: 0, color: Color::Red, flag: false }];
    let raw: [u8; 8] = unsafe { transmute(ins) };
    println!("{:?}", raw);
    let mut raw2 = raw; raw2[1] = 7; raw2[7] = 1;
    let back: [Instr; 2] = unsafe { transmute(raw2) };
    println!("{:?}", back);
    let one: Instr = unsafe { std::ptr::read_unaligned(raw2.as_ptr().add(4) as *const Instr) };
    println!("{:?}", one);
    let ps = [Pair { a: 1, b: -1 }, Pair { a: 0xffff, b: 2 }];
    let words: [u32; 2] = unsafe { transmute(ps) };
    println!("{:x?} {:?}", words, unsafe { transmute::<[u32; 2], [Pair; 2]>(words) });
}
