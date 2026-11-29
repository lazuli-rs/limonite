// T13 (docs/TORTURE.md): fieldless enums as numbers: #[repr(u8)], #[repr(i8/i16/u32/u64/i128)] and default-repr enums with explicit and negative discriminants, cast with `as`, made from bytes by match, transmute and pointer casts (also whole slices), ordered, sorted and stored in arrays; Ordering values from sort_by/cmp/partial_cmp matched, counted, transmuted, chained and stored
use std::cmp::Ordering::{self, Equal, Greater, Less};
use std::mem::{size_of, transmute};

#[repr(u8)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Op {
    Nop = 0,
    Push = 1,
    Pop = 2,
    Add = 10,
    Sub = 11,
    Jmp = 0x80,
    Halt = 255,
}

impl Op {
    fn from_byte(b: u8) -> Option<Op> {
        Some(match b {
            0 => Op::Nop,
            1 => Op::Push,
            2 => Op::Pop,
            10 => Op::Add,
            11 => Op::Sub,
            0x80 => Op::Jmp,
            255 => Op::Halt,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Color {
    Red,
    Green,
    Blue,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Weird {
    A = -3,
    B = 5,
    C,
    D = -128,
}

#[repr(i8)]
#[derive(Debug, Clone, Copy, PartialEq)]
enum Signed {
    Neg = -1,
    Zero = 0,
    Min = i8::MIN,
    Max = i8::MAX,
}

#[repr(i16)]
#[derive(Debug, Clone, Copy)]
enum Short {
    Lo = -30000,
    Hi = 30000,
}

#[repr(u32)]
#[derive(Debug, Clone, Copy, PartialEq)]
enum Word {
    One = 1,
    Big = 0xdead_beef,
    Max = u32::MAX,
}

#[repr(u64)]
#[derive(Debug, Clone, Copy, PartialEq)]
enum Long {
    Small = 3,
    Huge = 0xffff_0000_ffff_0000,
}

#[repr(i128)]
#[derive(Debug, Clone, Copy)]
enum Wider {
    Neg = -170141183460469231731687303715884105728,
    Pos = 0x7fff_ffff_ffff_ffff_ffff,
}

#[repr(C)]
#[derive(Debug, Clone, Copy)]
struct Instr {
    op: Op,
    arg: u8,
    color: Color,
    flag: bool,
}

fn repr_u8() {
    println!("-- #[repr(u8)]");
    let bytes = [1u8, 7, 1, 3, 10, 11, 2, 0, 0x80, 200, 255];
    let decoded: Vec<Option<Op>> = bytes.iter().map(|&b| Op::from_byte(b)).collect();
    println!("decoded {:?}", decoded);
    let valid: Vec<u8> = bytes.iter().copied().filter(|&b| Op::from_byte(b).is_some()).collect();
    let via_transmute: Vec<Op> = valid.iter().map(|&b| unsafe { transmute::<u8, Op>(b) }).collect();
    println!("transmuted {:?}", via_transmute);
    let as_bytes: Vec<u8> = via_transmute.iter().map(|&o| o as u8).collect();
    println!("as u8 {:?} equal {}", as_bytes, as_bytes == valid);
    println!("as i8 {} as i32 {} as u64 {} as i64 {}", Op::Halt as i8, Op::Jmp as i32, Op::Halt as u64, Op::Jmp as i8 as i64);
    // a byte slice read as a slice of Op, and back
    let ops: &[Op] = unsafe { std::slice::from_raw_parts(valid.as_ptr() as *const Op, valid.len()) };
    println!("slice {:?}", ops);
    let mut buf = [0u8, 1, 2, 10];
    {
        let ops: &mut [Op] = unsafe { std::slice::from_raw_parts_mut(buf.as_mut_ptr() as *mut Op, 4) };
        ops[0] = Op::Halt;
        ops.swap(1, 3);
        ops.sort();
    }
    println!("buf {:?}", buf);
    let ob: &[u8] = unsafe { std::slice::from_raw_parts(ops.as_ptr() as *const u8, ops.len()) };
    println!("back {:?}", ob);
    let arr: [Op; 4] = unsafe { transmute([0x80u8, 255, 1, 11]) };
    let word: u32 = unsafe { transmute(arr) };
    println!("array {:?} word {:#010x}", arr, word);
    let mut sorted = via_transmute.clone();
    sorted.sort_by(|a, b| b.cmp(a));
    println!("desc {:?} max {:?} min {:?}", sorted, sorted.iter().max(), sorted.iter().min());
    println!("cmp {:?} {:?} {}", Op::Push.cmp(&Op::Jmp), Op::Halt.partial_cmp(&Op::Nop), Op::Add < Op::Sub);
    // a tiny interpreter
    let prog = [Op::Push as u8, 5, Op::Push as u8, 7, Op::Add as u8, Op::Push as u8, 3, Op::Sub as u8, Op::Jmp as u8, 11, 99, Op::Halt as u8];
    let mut stack: Vec<i64> = Vec::new();
    let mut pc = 0;
    let mut trace = Vec::new();
    while pc < prog.len() {
        let op = Op::from_byte(prog[pc]).unwrap();
        trace.push(op);
        pc += 1;
        match op {
            Op::Nop => {}
            Op::Push => {
                stack.push(prog[pc] as i64);
                pc += 1;
            }
            Op::Pop => {
                stack.pop();
            }
            Op::Add | Op::Sub => {
                let b = stack.pop().unwrap();
                let a = stack.pop().unwrap();
                stack.push(if op == Op::Add { a + b } else { a - b });
            }
            Op::Jmp => pc = prog[pc] as usize,
            Op::Halt => break,
        }
    }
    println!("trace {:?} stack {:?}", trace, stack);
    let ins = [Instr { op: Op::Push, arg: 9, color: Color::Blue, flag: true }, Instr { op: Op::Halt, arg: 0, color: Color::Red, flag: false }];
    let raw: [u8; 8] = unsafe { transmute(ins) };
    println!("instr bytes {:?}", raw);
    let mut raw2 = raw;
    raw2[0] = Op::Sub as u8;
    raw2[2] = Color::Green as u8;
    raw2[7] = 1;
    let ins2: [Instr; 2] = unsafe { transmute(raw2) };
    println!("{:?}", ins2);
    let one: Instr = unsafe { std::ptr::read_unaligned(raw2.as_ptr().add(4) as *const Instr) };
    println!("read_unaligned {:?}", one);
}

fn default_repr() {
    println!("-- default repr");
    println!("sizes Color {} Weird {} Signed {} Short {} Word {} Long {} Wider {} Option<Color> {}", size_of::<Color>(), size_of::<Weird>(), size_of::<Signed>(), size_of::<Short>(), size_of::<Word>(), size_of::<Long>(), size_of::<Wider>(), size_of::<Option<Color>>());
    for b in 0u8..3 {
        let c: Color = unsafe { transmute(b) };
        println!("{b} -> {:?} as u8 {} as i64 {}", c, c as u8, c as i64);
    }
    let colors = [Color::Blue, Color::Red, Color::Green, Color::Red];
    let mut sorted = colors;
    sorted.sort();
    let bytes: [u8; 4] = unsafe { transmute(sorted) };
    println!("sorted {:?} bytes {:?}", sorted, bytes);
    let ws = [Weird::A, Weird::B, Weird::C, Weird::D];
    for w in ws {
        let raw: i8 = unsafe { transmute(w) };
        let back: Weird = unsafe { transmute(raw) };
        println!("{:?} as isize {} as u8 {} raw {} back {:?}", w, w as isize, w as u8, raw, back);
    }
    let mut ws2 = ws;
    ws2.sort();
    println!("weird sorted {:?}", ws2);
    let ss = [Signed::Neg, Signed::Zero, Signed::Min, Signed::Max];
    for s in ss {
        let raw: u8 = unsafe { transmute(s) };
        println!("{:?} as i8 {} as u8 {} as i32 {} raw {}", s, s as i8, s as u8, s as i32, raw);
    }
    let sh = [Short::Lo, Short::Hi];
    let raw: [u16; 2] = unsafe { transmute(sh) };
    println!("{:?} as i16 {} {} raw {:?}", sh, Short::Lo as i16, Short::Hi as u16, raw);
    let words = [Word::One, Word::Big, Word::Max];
    for w in words {
        let raw: u32 = unsafe { transmute(w) };
        println!("{:?} as u32 {:#x} as i32 {} as u8 {} raw {:#x} as u64 {}", w, w as u32, w as i32, w as u8, raw, w as u64);
    }
    let back: Word = unsafe { transmute(0xdead_beefu32) };
    println!("from u32 {:?} {}", back, back == Word::Big);
    for l in [Long::Small, Long::Huge] {
        let raw: u64 = unsafe { transmute(l) };
        println!("{:?} as u64 {:#x} as i64 {} as u32 {:#x} raw {:#x}", l, l as u64, l as i64, l as u32, raw);
    }
    let back: Long = unsafe { transmute(0xffff_0000_ffff_0000u64) };
    println!("from u64 {:?}", back);
    for w in [Wider::Neg, Wider::Pos] {
        let raw: i128 = unsafe { transmute(w) };
        println!("{:?} as i128 {} as u128 {:#x} as i64 {} raw {}", w, w as i128, w as u128, w as i64, raw);
    }
    let opt: [Option<Color>; 4] = [None, Some(Color::Red), Some(Color::Blue), None];
    let ob: [u8; 4] = unsafe { transmute(opt) };
    println!("Option<Color> bytes {:?}", ob);
}

#[derive(Debug, Clone)]
struct Person {
    name: &'static str,
    age: u32,
    score: f64,
}

fn orderings() {
    println!("-- Ordering");
    let mut people = vec![
        Person { name: "ana", age: 31, score: 7.5 },
        Person { name: "bo", age: 25, score: 9.0 },
        Person { name: "cy", age: 31, score: 6.0 },
        Person { name: "di", age: 19, score: 9.0 },
        Person { name: "ed", age: 25, score: f64::NAN },
        Person { name: "fa", age: 40, score: 1.0 },
        Person { name: "gu", age: 19, score: 2.5 },
    ];
    let mut counts = [0u32; 3];
    let mut seen: Vec<Ordering> = Vec::new();
    people.sort_by(|a, b| {
        let o = a.age.cmp(&b.age).then_with(|| b.name.cmp(a.name));
        counts[(o as i8 + 1) as usize] += 1;
        seen.push(o);
        o
    });
    let names: Vec<&str> = people.iter().map(|p| p.name).collect();
    println!("by age, name desc: {:?}", names);
    println!("comparisons: {} (less {}, equal {}, greater {})", seen.len(), counts[0], counts[1], counts[2]);
    let as_bytes: Vec<i8> = seen.iter().map(|&o| unsafe { transmute::<Ordering, i8>(o) }).collect();
    println!("as i8 {:?}", as_bytes);
    let back: Vec<Ordering> = as_bytes.iter().map(|&b| unsafe { transmute::<i8, Ordering>(b) }).collect();
    println!("equal after round trip {}", back == seen);
    people.sort_by(|a, b| match a.score.partial_cmp(&b.score) {
        Some(o) => o.reverse(),
        None => a.score.is_nan().cmp(&b.score.is_nan()),
    });
    println!("by score desc, NaN last: {:?}", people.iter().map(|p| (p.name, p.score)).collect::<Vec<_>>());
    people.sort_by(|a, b| a.score.total_cmp(&b.score));
    println!("total_cmp: {:?}", people.iter().map(|p| p.name).collect::<Vec<_>>());
    let pairs = [(1, 2), (2, 2), (3, 2), (2, 1), (2, 3)];
    for (a, b) in pairs {
        let o = i32::cmp(&a, &b);
        let label = match (o, o.reverse()) {
            (Less, Greater) => "less",
            (Equal, Equal) => "equal",
            (Greater, Less) => "greater",
            _ => "impossible",
        };
        println!("{a} vs {b}: {:?} {label} is_le {} is_ge {} then {:?} as i32 {}", o, o.is_le(), o.is_ge(), o.then(b.cmp(&a)), o as i32);
    }
    let parts: [Option<Ordering>; 4] = [1.0f64.partial_cmp(&2.0), f64::NAN.partial_cmp(&1.0), 0.0f64.partial_cmp(&-0.0), 3.0f64.partial_cmp(&1.0)];
    for p in parts {
        println!("partial {:?} -> {}", p, match p {
            Some(Less) => -1,
            Some(Equal) => 0,
            Some(Greater) => 1,
            None => 99,
        });
    }
    let mut ords = vec![Greater, Less, Equal, Less, Greater, Equal];
    ords.sort();
    println!("sorted orderings {:?} max {:?}", ords, ords.iter().max());
    let lex = [3u8, 1, 2].cmp(&[3u8, 1, 4]);
    let lex2 = "abc".cmp("ab");
    let lex3 = vec![Color::Red, Color::Blue].cmp(&vec![Color::Red, Color::Green]);
    println!("lexicographic {:?} {:?} {:?}", lex, lex2, lex3);
    let mut v = vec![5u32, 1, 4, 1, 5, 9, 2, 6, 5, 3, 5];
    let mut cmp_log = Vec::new();
    v.sort_unstable_by(|a, b| {
        let o = a.cmp(b);
        cmp_log.push(o as i8);
        o
    });
    println!("sort_unstable {:?} comparisons {}", v, cmp_log.len());
    let found = v.binary_search_by(|x| x.cmp(&4));
    let missing = v.binary_search_by(|x| x.cmp(&7));
    println!("binary_search {:?} {:?}", found, missing);
    let by_key = people.iter().max_by(|a, b| a.age.cmp(&b.age).then(a.name.cmp(b.name))).unwrap();
    let min_key = people.iter().min_by_key(|p| (p.age, std::cmp::Reverse(p.name))).unwrap();
    println!("max_by {} min_by_key {}", by_key.name, min_key.name);
    println!("clamp {:?} {:?}", Ordering::Less.max(Ordering::Equal), Greater.min(Less));
}

fn main() {
    repr_u8();
    default_repr();
    orderings();
}
