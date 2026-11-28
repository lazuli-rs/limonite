use unicode_width::{UnicodeWidthChar, UnicodeWidthStr}; fn main() { for s in ["abc", "日本", "é", "👍", "ﾊﾝ"] { println!("{s} {}", s.width()) } println!("{:?} {:?}", '\t'.width(), '界'.width()); }
