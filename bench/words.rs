use std::collections::HashMap;

fn count(text: &str) -> HashMap<String, usize> {
    let mut counts = HashMap::new();
    for word in text.split_whitespace() {
        let word = word.trim_matches(|c: char| !c.is_alphanumeric()).to_lowercase();
        if !word.is_empty() {
            *counts.entry(word).or_insert(0) += 1;
        }
    }
    counts
}

fn main() { let text = "The quick brown fox. The lazy dog! The end, quick -- the fox ran. ".repeat(2000); let mut n = 0; for _ in 0..5 { n += count(&text).len(); } println!("{n}"); }
