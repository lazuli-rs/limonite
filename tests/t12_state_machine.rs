// T12 (docs/TORTURE.md): a 12-variant state machine stepped with `*self = match mem::replace(self, Tmp) {…}`; variants share field names with the same and with different types (id: u32 everywhere, ticks: u64 vs u8, name: String vs &str, pos: usize vs (u8, u8)), more than 8 distinct names, in-place payload edits between transitions, a logged drop in some payloads, machines in a Vec swapped and replaced across variants
use std::fmt;
use std::mem;

struct Token(&'static str, u32);
impl Drop for Token {
    fn drop(&mut self) {
        println!("    drop Token({}, {})", self.0, self.1);
    }
}
impl fmt::Debug for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "Token({}, {})", self.0, self.1)
    }
}

#[derive(Debug)]
enum State {
    Idle,
    Start { id: u32, name: String },
    Reading { id: u32, buf: Vec<u8>, pos: usize },
    Parsing { id: u32, buf: Vec<u8>, pos: (u8, u8), depth: u8 },
    Waiting { id: u32, ticks: u64, tok: Token },
    Retry { id: u32, ticks: u8, name: &'static str },
    Done { id: u32, sum: u64 },
    Failed { id: u32, name: String, code: i32 },
    Pair(u32, u32),
    Single(String),
    Nested { id: u32, inner: Box<State>, tok: Token },
    Tmp,
}

use State::*;

impl State {
    fn step(&mut self, input: u8) {
        *self = match mem::replace(self, Tmp) {
            Idle => Start { id: input as u32, name: format!("job{input}") },
            Start { id, mut name } => {
                name.push('>');
                if input == 0 {
                    Failed { id, name, code: -1 }
                } else {
                    Reading { id, buf: vec![input], pos: name.len() }
                }
            }
            Reading { id, mut buf, pos } => {
                buf.push(input);
                if buf.len() >= 3 {
                    Parsing { id, pos: (pos as u8, buf.len() as u8), depth: 0, buf }
                } else {
                    Reading { id, buf, pos: pos + 1 }
                }
            }
            Parsing { id, buf, pos, depth } => {
                if input == b'(' {
                    Parsing { id, buf, pos: (pos.0, pos.1 + 1), depth: depth + 1 }
                } else if input == b')' && depth > 0 {
                    Parsing { id, buf, pos: (pos.1, pos.0), depth: depth - 1 }
                } else if depth == 0 {
                    let sum = buf.iter().map(|&b| b as u64).sum::<u64>() << 33;
                    Waiting { id, ticks: sum, tok: Token("wait", id) }
                } else {
                    Failed { id, name: format!("depth {depth} at {pos:?}"), code: input as i32 }
                }
            }
            Waiting { id, ticks, tok } => {
                if input % 2 == 0 {
                    // the token is dropped here, when the arm ends
                    Done { id, sum: ticks + tok.1 as u64 }
                } else {
                    let t = (ticks >> 33) as u8;
                    mem::forget(Token("forgotten", 0));
                    drop(tok);
                    Retry { id, ticks: t, name: "retry" }
                }
            }
            Retry { id, ticks, name } => {
                if ticks == 0 {
                    Single(name.to_uppercase())
                } else {
                    Retry { id, ticks: ticks.saturating_sub(input), name }
                }
            }
            Done { id, sum } => Pair(id, (sum >> 33) as u32),
            Failed { id, name, code } => Nested { id, inner: Box::new(Start { id: id + 1, name }), tok: Token("nest", code as u32) },
            Pair(a, b) => {
                if a > b {
                    Pair(b, a)
                } else {
                    Single(format!("{a}..{b}"))
                }
            }
            Single(s) => {
                if s.len() > 6 {
                    Idle
                } else {
                    Single(s + &(input as char).to_string())
                }
            }
            Nested { id, mut inner, tok } => {
                inner.step(input);
                match *inner {
                    Reading { .. } => Nested { id, inner, tok },
                    other => {
                        println!("    unnesting {:?}", tok);
                        other
                    }
                }
            }
            Tmp => panic!("stepped a Tmp"),
        };
    }

    fn id(&self) -> Option<u32> {
        match self {
            Start { id, .. } | Reading { id, .. } | Parsing { id, .. } | Waiting { id, .. } | Retry { id, .. } | Done { id, .. } | Failed { id, .. } | Nested { id, .. } => Some(*id),
            Pair(a, _) => Some(*a),
            Idle | Single(_) | Tmp => None,
        }
    }

    // edit the payload in place, without replacing the variant
    fn poke(&mut self) {
        match self {
            Start { name, .. } => name.push('*'),
            Reading { pos, buf, .. } => {
                *pos += 100;
                buf.insert(0, 0xff);
            }
            Parsing { pos, depth, .. } => {
                pos.0 = pos.0.wrapping_add(1);
                *depth += 0;
            }
            Waiting { ticks, .. } => *ticks |= 1,
            Retry { ticks, .. } => *ticks = ticks.wrapping_add(1),
            Done { sum, .. } => *sum = sum.wrapping_mul(3),
            Failed { code, .. } => *code -= 1,
            Pair(a, b) => mem::swap(a, b),
            Single(s) => s.insert(0, '<'),
            Nested { inner, .. } => inner.poke(),
            Idle | Tmp => {}
        }
    }
}

fn run(label: &str, inputs: &[u8], poke_at: &[usize]) {
    println!("-- {label}");
    let mut s = Idle;
    for (i, &b) in inputs.iter().enumerate() {
        s.step(b);
        if poke_at.contains(&i) {
            s.poke();
            println!("  {i:2} {:3} poked {:?}", b, s);
        } else {
            println!("  {i:2} {:3} {:?}", b, s);
        }
    }
    println!("  final id {:?} discriminant same as Idle: {}", s.id(), mem::discriminant(&s) == mem::discriminant(&Idle));
}

fn many() {
    println!("-- a Vec of machines");
    let mut v: Vec<State> = (0..6).map(|_| Idle).collect();
    for round in 0..9u8 {
        for (k, s) in v.iter_mut().enumerate() {
            let input = match (round as usize + k) % 5 {
                0 => 0,
                1 => b'(',
                2 => b')',
                3 => 7,
                _ => round * 10 + k as u8,
            };
            s.step(input);
        }
        v.swap(0, 5);
        if round == 4 {
            let old = mem::replace(&mut v[2], Single("swapped in".into()));
            println!("  replaced {:?}", old);
            let (l, r) = v.split_at_mut(3);
            mem::swap(&mut l[1], &mut r[1]);
        }
        let ids: Vec<Option<u32>> = v.iter().map(State::id).collect();
        println!("  round {round}: {:?}", ids);
    }
    for s in &v {
        println!("  {:?}", s);
    }
    println!("  dropping the Vec");
    drop(v);
    println!("  dropped");
}

fn main() {
    run("happy path", &[5, 1, 2, 3, b'(', b')', b'x', 4, 0, 0, 1, 2], &[]);
    run("failure and nesting", &[9, 0, 0, 1, 2, 3, 4, 5, 6, 7, 8], &[3, 6]);
    run("retry", &[3, 2, 2, 2, b'(', b')', 8, 1, 40, 1, 1, 1, 1, 1, 1, 1, 1], &[2, 5, 9]);
    run("parse failure", &[1, 1, 1, 1, b'(', b'(', b')', b'q', 0, 0], &[4]);
    many();
    let sizes = [mem::size_of::<State>(), mem::size_of::<Option<State>>()];
    println!("sizes {:?}", sizes);
}
