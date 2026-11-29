// References to plain values used every ordinary way, with no address taken: in the JS output they are the values
// themselves, and docs/REFERENCES.md's work must leave them so (and this program's output unchanged).
use std::collections::{BTreeMap, HashMap};

fn bigger<'a>(a: &'a u32, b: &'a u32) -> &'a u32 { if a >= b { a } else { b } }
fn first_even(v: &[u32]) -> Option<&u32> { v.iter().find(|x| *x % 2 == 0) }
fn count_true(flags: &[bool]) -> usize { flags.iter().filter(|f| **f).count() }
fn describe(c: &char, o: &Option<u8>) -> String { format!("{c}{}", o.map_or("-".to_string(), |x| x.to_string())) }
fn apply<F: Fn(&u32) -> u32>(f: F, x: &u32) -> u32 { f(x) }
fn max_by<T, K: Ord>(v: &[T], key: impl Fn(&T) -> K) -> Option<&T> { v.iter().max_by_key(|x| key(x)) }
struct Holder<'a> { r: &'a u32, label: &'a str }
fn sum_holders(hs: &[Holder]) -> u32 { hs.iter().map(|h| *h.r).sum() }

fn main() {
    let (a, b) = (3u32, 8u32);
    let v = vec![7u32, 4, 9, 2];
    println!("{} {:?} {:?} {}", bigger(&a, &b), first_even(&v), first_even(&[1, 3]), count_true(&[true, false, true]));
    println!("{} {}", describe(&'x', &Some(4)), describe(&'y', &None));
    let k = 10u32;
    println!("{} {:?}", apply(|x| x * 2 + k, &v[2]), max_by(&v, |x| *x % 5));

    // references in collections, sorted and looked up
    let mut refs: Vec<&u32> = v.iter().collect();
    refs.sort();
    let mut by_name: HashMap<&str, &u32> = HashMap::new();
    by_name.insert("a", &a);
    by_name.insert("b", &b);
    let ordered: BTreeMap<&u32, char> = [(&v[0], 'p'), (&v[1], 'q')].into_iter().collect();
    println!("{:?} {:?} {:?}", refs, by_name.get("b").copied(), ordered);

    // in structs, through Option and closures, and compared by value
    let hs = [Holder { r: &v[0], label: "first" }, Holder { r: &b, label: "b" }];
    let found = hs.iter().find(|h| *h.r > 7).map(|h| h.label);
    let same_value = hs[0].r == &v[0] && &a != &b;
    println!("{} {:?} {}", sum_holders(&hs), found, same_value);
    let mut acc = 0u32;
    v.iter().for_each(|x| acc += x);
    let total: u32 = v.iter().copied().filter(|x| x > &3).sum();
    println!("{acc} {total} {}", v.iter().rev().map(|x| x.to_string()).collect::<Vec<_>>().join(","));
}
