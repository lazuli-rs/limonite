// str's searches with a &str or char pattern (contains, starts_with, ends_with, replace, replacen) run on JS's own
// text search (shims.rs); other patterns compile std's body. Each must answer as std does, empty patterns and text
// outside ASCII included.
fn main() {
    let texts = ["top-start", "bottom-end", "", "start", "ünïcødé-start-ünï", "a😀b😀c", "aaaa", "end-start-end"];
    let pats = ["start", "end", "", "-", "ünï", "😀", "aa", "x"];
    for t in texts {
        for p in pats {
            println!("{t:?} {p:?}: {} {} {} {:?} {:?} {:?} {:?}", t.contains(p), t.starts_with(p), t.ends_with(p), t.replace(p, "<>"),
                t.replacen(p, "_", 1), t.replacen(p, "$&", 2), t.replacen(p, "", 0));
        }
        for c in ['-', 'a', 'ü', '😀', 'z'] {
            println!("{t:?} {c:?}: {} {} {} {:?} {:?}", t.contains(c), t.starts_with(c), t.ends_with(c), t.replace(c, "+"), t.replacen(c, "", 1));
        }
        // other patterns: std's own body
        println!("{t:?} other: {} {} {:?} {:?}", t.contains(|c: char| c.is_ascii_digit()), t.starts_with(['t', 'b']), t.replace(char::is_alphabetic, "."), t.replacen(&String::from("-"), "=", 1));
    }
    // a String's text, a slice of one, and text that was changed byte by byte
    let mut s = String::from("placement-start");
    s.push('!');
    let tail = &s[10..];
    println!("{} {} {:?} {:?}", s.contains("ment-st"), tail.starts_with("start"), tail.replace("t", "T"), s.replacen('t', "", 2));
    let mut b = String::from("abc").into_bytes();
    b[1] = b'x';
    let changed = String::from_utf8(b).unwrap();
    println!("{} {:?}", changed.contains("ax"), changed.replace("x", "yy"));
}
