// T29 (docs/TORTURE.md): String and &str over multi-byte text: slicing at char boundaries, find, split, &mut str edits, from_utf8 errors, {:?} escapes and float formatting
use std::fmt::Write as _;

fn main() {
    let s = String::from("añb€c😀d\u{301}e日本語fÿ");
    println!("len {} chars {} bytes {:?}", s.len(), s.chars().count(), &s.as_bytes()[..8]);
    // every char boundary, and slices between pairs of them
    let bounds: Vec<usize> = (0..=s.len()).filter(|&i| s.is_char_boundary(i)).collect();
    println!("boundaries {:?}", bounds);
    for w in bounds.windows(3).step_by(2) { print!("[{}] ", &s[w[0]..w[2]]); }
    println!();
    println!("get {:?} {:?} {:?} {:?}", s.get(1..3), s.get(1..2), s.get(..s.len()), s.get(5..100));
    println!("char_indices {:?}", s.char_indices().filter(|(_, c)| !c.is_ascii()).collect::<Vec<_>>());
    println!("rev {}", s.chars().rev().collect::<String>());
    println!("split_at {:?}", s.split_at(7));
    println!("floor/ceil {:?}", (0..s.len()).filter(|i| !s.is_char_boundary(*i)).map(|i| (i, s.floor_char_boundary(i), s.ceil_char_boundary(i))).take(5).collect::<Vec<_>>());

    // find and friends with chars, strs, closures and char sets
    println!("find {:?} {:?} {:?} {:?} {:?}", s.find('€'), s.find("日本"), s.find(|c: char| c as u32 > 0xffff), s.rfind(['b', 'e']), s.find("zz"));
    println!("matches {:?}", "ababa€ab€a".match_indices("ab").collect::<Vec<_>>());
    println!("rmatches {:?}", "ababa€ab€a".rmatch_indices('a').map(|(i, _)| i).collect::<Vec<_>>());
    println!("contains {} {} starts {} ends {}", s.contains("€c😀"), s.contains('x'), s.starts_with("añ"), s.ends_with('ÿ'));
    println!("strip {:?} {:?}", s.strip_prefix("añ"), s.strip_suffix("€"));

    // split in its many forms
    let csv = "α,β,,γδ, ε ,日,";
    println!("split {:?}", csv.split(',').collect::<Vec<_>>());
    println!("splitn {:?}", csv.splitn(3, ',').collect::<Vec<_>>());
    println!("rsplitn {:?}", csv.rsplitn(3, ',').collect::<Vec<_>>());
    println!("terminator {:?}", csv.split_terminator(',').collect::<Vec<_>>());
    println!("inclusive {:?}", csv.split_inclusive(',').collect::<Vec<_>>());
    println!("once {:?} {:?}", csv.split_once(",,"), csv.rsplit_once('γ'));
    println!("whitespace {:?}", "  a\u{3000}b\tc\u{a0}d \n é ".split_whitespace().collect::<Vec<_>>());
    println!("ascii ws {:?}", "  a\u{3000}b\tc\u{a0}d \n é ".split_ascii_whitespace().collect::<Vec<_>>());
    println!("lines {:?}", "one\r\ntwo\n\nthree\r\n".lines().collect::<Vec<_>>());
    println!("by str {:?}", "a€€b€€€c".split("€€").collect::<Vec<_>>());
    println!("by fn {:?}", "x1y22z333".split(char::is_numeric).collect::<Vec<_>>());
    println!("trim {:?} {:?} {:?}", "\u{2003} hé \t".trim(), "xxhéxx".trim_matches('x'), "123abc456".trim_start_matches(char::is_numeric));

    // case changes, in place and copying
    let mut m = String::from("Grüße, straße ǅ ΣΑΣ İi abc");
    println!("upper {} lower {}", m.to_uppercase(), m.to_lowercase());
    m.make_ascii_uppercase();
    println!("ascii upper {}", m);
    m.make_ascii_lowercase();
    println!("ascii lower {}", m);
    // &mut str: edit a slice of a String in place
    {
        let tail: &mut str = &mut m[8..];
        tail.make_ascii_uppercase();
    }
    println!("tail upper {}", m);
    let mut buf = String::from("hello wörld");
    let (a, b) = buf.as_mut_str().split_at_mut(6);
    a.make_ascii_uppercase();
    b.make_ascii_uppercase();
    println!("split_at_mut {}", buf);
    println!("eq_ignore {} {}", "HeLLo".eq_ignore_ascii_case("hello"), "Ä".eq_ignore_ascii_case("ä"));

    // building and editing
    let mut t = String::with_capacity(4);
    for (i, c) in "日本€a😀".chars().enumerate() { t.push(c); t.push_str(&i.to_string()); }
    t.insert(0, 'ß');
    t.insert_str(5, "<>");
    println!("built {} len {}", t, t.len());
    println!("pop {:?} remove {:?} now {}", t.pop(), t.remove(2), t);
    t.retain(|c| !c.is_ascii_digit());
    println!("retain {}", t);
    t.replace_range(2..4, "–");
    println!("replace_range {}", t);
    let drained: String = t.drain(..5).collect();
    println!("drained {:?} rest {:?}", drained, t);
    t.truncate(t.char_indices().nth(2).map_or(t.len(), |(i, _)| i));
    println!("truncate {:?}", t);
    println!("replace {} {}", "a-b-c-€".replace('-', "→"), "aaaa".replacen("a", "bb", 3));
    println!("repeat {}", "é·".repeat(4));
    let joined = ["α", "", "γ"].join("|");
    let concat = ["x", "€", "y"].concat();
    println!("join {} concat {}", joined, concat);
    let mut w = String::new();
    write!(w, "{}-{:>5}-{:<4}|{:^7}|", 'ü', "ab", "é", "日本").unwrap();
    println!("write {} {}", w, w.len());

    // from_utf8 and its errors
    let samples: [&[u8]; 9] = [b"plain", b"caf\xc3\xa9", b"\xff", b"ab\xc3", b"\xe2\x82", b"x\xe2\x28\xa1", b"\xf0\x9f\x98\x80!", b"\xed\xa0\x80", b"\xc0\xaf"];
    for bytes in samples {
        match std::str::from_utf8(bytes) {
            Ok(v) => println!("ok {:?}", v),
            Err(e) => println!("err valid_up_to {} error_len {:?} msg {}", e.valid_up_to(), e.error_len(), e),
        }
    }
    let e = String::from_utf8(vec![b'a', 0xc3, b'b']).unwrap_err();
    println!("String err {} bytes {:?} lossy {}", e, e.as_bytes(), String::from_utf8_lossy(e.as_bytes()));
    println!("lossy {}", String::from_utf8_lossy(b"a\xffb\xe2\x82c\xf0\x9f\x98"));
    println!("utf16 {:?} {:?}", String::from_utf16(&[0x61, 0xd83d, 0xde00, 0x62]), String::from_utf16(&[0xd800]).is_err());
    println!("utf16 lossy {}", String::from_utf16_lossy(&[0x61, 0xdc00, 0x62]));
    println!("encode_utf16 {:?}", "a😀€".encode_utf16().collect::<Vec<_>>());

    // {:?} escapes
    println!("{:?}", "tab\there \"q\" \\ \n nul\0 bell\x07 del\x7f é \u{200b} \u{feff} \u{301}x \u{10ffff} 😀");
    println!("{:?} {:?} {:?} {:?} {:?}", '\'', '"', '\u{0}', '\u{301}', 'é');
    println!("{}", "e\u{301}".escape_default());
    println!("{}", "tab\t é😀".escape_unicode());
    println!("{}", "a\u{301}\u{200d}b\n".escape_debug());
    println!("{:>8?}|{:<10?}|", "é", 'ß');

    // float formatting
    let fs = [0.0f64, -0.0, 1.0, 0.1, 1.0 / 3.0, 2.5, -1e-7, 1e21, 1e15, 123456789.125, f64::MAX, f64::MIN_POSITIVE, 5e-324, f64::NAN, f64::INFINITY, -f64::INFINITY, 0.3];
    for f in fs {
        println!("{} | {:?} | {:.3} | {:e} | {:E} | {:10.2} | {:+} | {:<12.1}| {:015.4}", f, f, f, f, f, f, f, f, f);
    }
    let gs = [0.1f32, 16777217.0, 1.0e-45, 3.4028235e38, -2.5, 1.0 / 3.0];
    for g in gs { println!("f32 {} {:?} {:.10} {:e}", g, g, g, g); }
    println!("{:.0} {:.0} {:.0} {:.0} {:.1} {:.1}", 0.5, 1.5, 2.5, -0.5, 0.25, 0.35);
    println!("{:#?} {:8.3e} {:<+9.2e}|", 1.0f64, 123456.0, -0.000123);
    println!("parse {:?} {:?} {:?} {:?} {:?}", "3.14".parse::<f64>(), "1e400".parse::<f64>(), "-nan".parse::<f64>().map(|f| f.is_nan()), "0x10".parse::<f64>().is_err(), ".5e-3".parse::<f32>());
    println!("ints {:x} {:#X} {:#o} {:#b} {:08.3} {:+}", 255u8, 3054i32, 8, 5u8, -7, 0);
    println!("width* {:>1$} {2:^w$.p$}", "ab", 6, 2.71828, w = 9, p = 2);
}
