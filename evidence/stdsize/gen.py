T = {
 "empty": 'fn main() { println!("hi"); }',
 "map_int": 'use std::collections::HashMap;\nfn main() { let mut m: HashMap<u32, u32> = HashMap::new(); for i in 0..5 { m.insert(i, i * 2); } println!("{}", m.len()); if let Some(v) = m.get(&3) { println!("{v}"); } }',
 "map_string": 'use std::collections::HashMap;\nfn main() { let mut m: HashMap<String, u32> = HashMap::new(); for w in ["a", "b", "a"] { *m.entry(w.to_string()).or_insert(0) += 1; } println!("{}", m.len()); if let Some(v) = m.get("a") { println!("{v}"); } }',
 "map_iter": 'use std::collections::HashMap;\nfn main() { let mut m: HashMap<String, u32> = HashMap::new(); for w in ["a", "b", "a"] { *m.entry(w.to_string()).or_insert(0) += 1; } let mut t = 0; for (k, v) in m { t += v + k.len() as u32; } println!("{t}"); }',
 "sort": 'fn main() { let mut v: Vec<(String, u32)> = vec![("b".to_string(), 1), ("a".to_string(), 2)]; v.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0))); for (w, n) in &v { println!("{w}: {n}"); } }',
 "split": 'fn main() { let text = std::hint::black_box("The quick fox."); for w in text.split_whitespace() { println!("{w}"); } }',
 "trim": 'fn main() { let w = std::hint::black_box("--The."); println!("{}", w.trim_matches(|c: char| !c.is_alphanumeric())); }',
 "lower": 'fn main() { let w = std::hint::black_box("The"); println!("{}", w.to_lowercase()); }',
}
for k, v in T.items(): open(f"build/sz/{k}.rs", "w").write(v + "\n")
