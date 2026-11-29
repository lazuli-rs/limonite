// T37 (docs/TORTURE.md): a String whose storage changes form (joins, in-place edits, byte views) while as_ptr, as_bytes, &mut str and as_mut_vec results are in use; from_utf8_unchecked over a Vec<u8>; offsets from as_ptr differences; into_bytes and back
fn off(base: &str, part: &str) -> usize { part.as_ptr() as usize - base.as_ptr() as usize }
fn show(p: *const u8, n: usize) -> String { (0..n).map(|i| unsafe { *p.add(i) } as char).collect() }

fn main() {
    // a String built by joining, with room reserved so later pushes do not move it
    let mut s = String::with_capacity(64);
    s.push_str("hello");
    s += ", ";
    s.push_str(&format!("{}!", "world"));
    // as_ptr goes through a shared &str: good until the next change; a pointer from as_mut_vec is good until the buffer moves
    let p0 = s.as_ptr();
    let bytes0 = s.as_bytes();
    println!("{:?} len {} via as_ptr {:?} as_bytes {:?} same {}", s, s.len(), show(p0, s.len()), &bytes0[7..], bytes0.as_ptr() == p0);
    let p = unsafe { s.as_mut_vec() }.as_mut_ptr() as *const u8;
    println!("via vec ptr {:?} same as as_ptr {} upper copy {:?} find {:?} {:?}", show(p, s.len()), p == s.as_ptr(), s.to_uppercase(), s.find('w'), s.split(", ").collect::<Vec<_>>());
    // more joins: the old pointer still reads the start
    s.push_str(" and more");
    s.push('é');
    println!("after push via old ptr {:?} bytes {:?}", show(p, 5), &s.as_bytes()[s.len() - 2..]);
    // an in-place edit through &mut str, then read through the pointer taken before it
    s.make_ascii_uppercase();
    println!("after upper via old ptr {:?} s {:?}", show(p, 12), s);
    {
        let m: &mut str = s.as_mut_str();
        let (a, b) = m.split_at_mut(7);
        a.make_ascii_lowercase();
        b[..5].make_ascii_lowercase();
    }
    println!("after &mut str {:?} via old ptr {:?}", s, show(p, s.len() - 2));
    // as_bytes pointer and slice
    let bp = s.as_bytes().as_ptr();
    println!("as_bytes ptr same {} first {}", bp == p, unsafe { *bp.add(7) } as char);
    // writes through as_mut_vec show through the str and through older pointers
    unsafe {
        let v = s.as_mut_vec();
        v[0] = b'J';
        v.extend_from_slice(b"\xc3\xbc!");
        let vp = v.as_mut_ptr();
        *vp.add(1) = b'E';
    }
    println!("after as_mut_vec {:?} len {} via old ptr {:?}", s, s.len(), show(p, 3));
    // a raw write through the as_ptr pointer (made mutable from as_mut_ptr), then read as a str
    let mp = s.as_mut_ptr();
    unsafe { *mp.add(2) = b'L'; *mp.add(3) = b'L'; }
    println!("after raw write {:?} find {:?}", s, s.find("LL"));
    // pointers into the middle, taken from &str slices, read after an edit
    let mid = unsafe { p.add(7) };
    println!("slice ptr is mid {}", s[7..].as_ptr() == mid);
    s.replace_range(0..5, "HOWDY");
    println!("after replace_range same len {:?} mid {:?}", s, show(mid, 5));
    println!("offsets {:?}", s.split(' ').map(|w| (off(&s, w), w.len())).collect::<Vec<_>>());
    println!("char offsets {:?}", s.char_indices().filter(|(_, c)| !c.is_ascii()).map(|(i, _)| i).collect::<Vec<_>>());
    println!("match offsets {:?}", s.matches(|c: char| c.is_ascii_uppercase()).map(|m| off(&s, m)).collect::<Vec<_>>());
    let t = s.trim_start_matches(|c: char| c != ' ');
    println!("trim offset {} {:?}", off(&s, t), &t[..4]);

    // from_utf8_unchecked over a Vec<u8> built as bytes, then used as text and edited as text
    let mut bytes: Vec<u8> = Vec::with_capacity(32);
    bytes.extend_from_slice("日本".as_bytes());
    bytes.push(b'-');
    bytes.extend_from_slice(&[0xe2, 0x82, 0xac]);
    let bp2 = bytes.as_ptr();
    let mut u = unsafe { String::from_utf8_unchecked(bytes) };
    println!("unchecked {:?} len {} chars {} same buffer {}", u, u.len(), u.chars().count(), u.as_ptr() == bp2);
    u.push_str("zz");
    u.insert(3, '+');
    println!("edited {:?} via old ptr {:?}", u, unsafe { std::str::from_utf8(std::slice::from_raw_parts(bp2, 3)) });
    let us: &str = unsafe { std::str::from_utf8_unchecked(&u.as_bytes()[3..7]) };
    println!("unchecked slice {:?} offset {}", us, off(&u, us));
    // into_bytes and back: the same buffer, editable as bytes in between
    let cap = u.capacity();
    let mut raw = u.into_bytes();
    println!("into_bytes {:?} cap kept {}", raw, raw.capacity() == cap);
    raw[3] = b'X';
    raw.retain(|&b| b != b'z');
    raw.extend_from_slice("ñ".as_bytes());
    let back = String::from_utf8(raw).unwrap();
    println!("back {:?}", back);
    let mut raw2 = back.into_bytes();
    raw2.truncate(2);
    let err = String::from_utf8(raw2).unwrap_err();
    println!("err {} bytes {:?}", err, err.as_bytes());
    let mut again = String::from_utf8_lossy(&err.into_bytes()).into_owned();
    again.push('✓');
    println!("lossy {:?} {:?}", again, again.as_bytes());

    // a &str kept as a pointer and length across a conversion of its String to bytes and back
    let mut w = String::from("abcdef");
    w.reserve(16);
    let (wp, wn) = (unsafe { w.as_mut_vec() }.as_ptr(), w.len());
    let mut wb = w.into_bytes();
    wb[0] = b'A';
    let w = String::from_utf8(wb).unwrap();
    println!("across into_bytes {:?} {:?}", w, unsafe { std::str::from_utf8_unchecked(std::slice::from_raw_parts(wp, wn)) });
    // Box<str>, Rc<str> and &'static str from leaked Strings
    let boxed: Box<str> = w.clone().into_boxed_str();
    let leaked: &'static mut str = String::from("leaky").leak();
    leaked.make_ascii_uppercase();
    println!("boxed {:?} leaked {:?} {}", boxed, leaked, boxed.as_ptr() == w.as_ptr());
    let lens: Vec<usize> = [&*boxed, &*leaked, w.as_str()].iter().map(|x| x.len()).collect();
    println!("lens {:?}", lens);
    // the ptr range of a String covers its slices
    let r = w.as_bytes().as_ptr_range();
    let sub = &w[2..4];
    println!("range {} {}", sub.as_ptr() as usize - r.start as usize, r.end as usize - sub.as_ptr() as usize);
    // edits that grow past the capacity move the buffer: read only through fresh pointers then
    let mut g = String::from("x");
    for i in 0..40 { g.push(char::from(b'a' + (i % 26) as u8)); if i % 9 == 0 { g.push('€') } }
    let gp = g.as_ptr();
    println!("grown {} {:?} via fresh ptr {:?}", g.len(), &g[..12], show(gp, 4));
    let _ = unsafe { Box::from_raw(leaked as *mut str) };
}
