//! URL, URLSearchParams, encodeURIComponent and its kin, and RegExp, against what Node gives for the same JS (each test
//! quotes the JS and Node's output). Runs natively (`cargo test`) and compiled to JS (`limonite test`), with the same
//! expectations.
use port::{decode_uri, decode_uri_component, encode_uri, encode_uri_component, RegExp, RegExpMatch, Thrown, URLSearchParams, URL};

fn name<T>(r: Result<T, Thrown>) -> String { match r { Ok(_) => "ok".into(), Err(e) => e.error_name().unwrap_or_else(|| "?".into()) } }
fn parts(u: &URL) -> [String; 11] { [u.href(), u.origin(), u.protocol(), u.username(), u.password(), u.host(), u.hostname(), u.port(), u.pathname(), u.search(), u.hash()] }
fn url(i: &str, b: Option<&str>) -> URL { URL::new(i, b).unwrap() }
fn s(v: &[&str]) -> Vec<String> { v.iter().map(|x| x.to_string()).collect() }
fn pairs(v: &[(&str, &str)]) -> Vec<(String, String)> { v.iter().map(|(a, b)| (a.to_string(), b.to_string())).collect() }
fn re(p: &str, f: &str) -> RegExp { RegExp::new(p, f).unwrap() }
fn m(index: usize, groups: &[Option<&str>], named: &[(&str, Option<&str>)]) -> RegExpMatch {
    RegExpMatch { index, groups: groups.iter().map(|g| g.map(String::from)).collect(), named: named.iter().map(|(n, v)| (n.to_string(), v.map(String::from))).collect() }
}
fn opts(v: &[Option<&str>]) -> Vec<Option<String>> { v.iter().map(|x| x.map(String::from)).collect() }

// ---- URL

// new URL("/a/b?x=1#h", "http://sr") → href, origin, protocol, username, password, host, hostname, port, pathname, search, hash
//   →  "http://sr/a/b?x=1#h","http://sr","http:","","","sr","sr","","/a/b","?x=1","#h"
// new URL("../c", "http://sr/a/b/").pathname  →  "/a/c"
// new URL("http://sr/a b/é/%7e").pathname  →  "/a%20b/%C3%A9/%7e"
// new URL("HTTP://User:Pw@SR:80/A/./b/../c").href  →  "http://User:Pw@sr/A/c"
// new URL("?p=1", "http://a/b/c").href, new URL("#x", "http://a/b?q").href, new URL("//h/p", "https://a").href
//   →  "http://a/b/c?p=1", "http://a/b?q#x", "https://h/p"
#[test]
fn url_parsing() {
    assert_eq!(parts(&url("/a/b?x=1#h", Some("http://sr"))), ["http://sr/a/b?x=1#h", "http://sr", "http:", "", "", "sr", "sr", "", "/a/b", "?x=1", "#h"]);
    assert_eq!(url("../c", Some("http://sr/a/b/")).pathname(), "/a/c");
    assert_eq!(url("http://sr/a b/é/%7e", None).pathname(), "/a%20b/%C3%A9/%7e");
    assert_eq!(url("HTTP://User:Pw@SR:80/A/./b/../c", None).href(), "http://User:Pw@sr/A/c");
    assert_eq!(url("?p=1", Some("http://a/b/c")).href(), "http://a/b/c?p=1");
    assert_eq!(url("#x", Some("http://a/b?q")).href(), "http://a/b?q#x");
    assert_eq!(url("//h/p", Some("https://a")).href(), "https://h/p");
    // new URL("mailto:x@y")  →  "mailto:x@y","null","mailto:","","","","","","x@y","",""
    assert_eq!(parts(&url("mailto:x@y", None)), ["mailto:x@y", "null", "mailto:", "", "", "", "", "", "x@y", "", ""]);
}

// new URL("nope"), new URL("x", "bad")  →  TypeError, TypeError;  URL.canParse("/x", "http://a"), URL.canParse("/x")  →  true, false
#[test]
fn url_errors() {
    assert_eq!(name(URL::new("nope", None)), "TypeError");
    assert_eq!(name(URL::new("x", Some("bad"))), "TypeError");
    assert!(URL::can_parse("/x", Some("http://a")));
    assert!(!URL::can_parse("/x", None));
    assert!(URL::parse("/x", None).is_none());
    // const u = new URL("http://a/b"); u.href = "::"  →  TypeError, and u.href is still "http://a/b"
    let u = url("http://a/b", None);
    assert_eq!(name(u.set_href("::")), "TypeError");
    assert_eq!(u.href(), "http://a/b");
}

// const u = new URL("http://a/b"); u.pathname = "/new path/é"; u.hash = "frag"; u.port = "8080"; u.protocol = "https";
// u.username = "me"; u.href  →  "https://me@a:8080/new%20path/%C3%A9#frag"
// u.port = "443"; u.href, u.host  →  "https://me@a/new%20path/%C3%A9#frag", "a"
#[test]
fn url_setters() {
    let u = url("http://a/b", None);
    u.set_pathname("/new path/é");
    u.set_hash("frag");
    u.set_port("8080");
    u.set_protocol("https");
    u.set_username("me");
    assert_eq!(u.href(), "https://me@a:8080/new%20path/%C3%A9#frag");
    u.set_port("443");
    assert_eq!((u.href(), u.host()), ("https://me@a/new%20path/%C3%A9#frag".into(), "a".into()));
    assert_eq!(u.to_string(), u.href());
}

// const u = new URL("http://a/?q=1&r=2"); u.searchParams.set("q", "x y"); u.href  →  "http://a/?q=x+y&r=2"
// u.search = "?z=3"; u.searchParams.get("z")  →  "3"
// u.searchParams.delete("z"); u.href, u.search  →  "http://a/", ""
#[test]
fn url_search_params_linked() {
    let u = url("http://a/?q=1&r=2", None);
    u.search_params().set("q", "x y");
    assert_eq!(u.href(), "http://a/?q=x+y&r=2");
    let p = u.search_params();
    u.set_search("?z=3");
    assert_eq!(p.get("z").as_deref(), Some("3"));
    p.delete("z", None);
    assert_eq!((u.href(), u.search()), ("http://a/".into(), "".into()));
}

// ---- URLSearchParams

// const p = new URLSearchParams("?a=1&b=2&a=3"); p.get("a"), p.getAll("a"), p.has("b"), p.has("a", "3"), p.has("a", "4"),
// p.size, p.toString(), p.get("zz")  →  "1",["1","3"],true,true,false,3,"a=1&b=2&a=3",null
#[test]
fn params_reading() {
    let p = URLSearchParams::parse("?a=1&b=2&a=3");
    assert_eq!(p.get("a").as_deref(), Some("1"));
    assert_eq!(p.get_all("a"), s(&["1", "3"]));
    assert!(p.has("b", None) && p.has("a", Some("3")) && !p.has("a", Some("4")));
    assert_eq!(p.size(), 3);
    assert_eq!(p.to_string(), "a=1&b=2&a=3");
    assert_eq!(p.get("zz"), None);
    // [...new URLSearchParams("a=%20b+c&d&=e&f=%zz")]  →  ["a"," b c"],["d",""],["","e"],["f","%zz"]
    assert_eq!(URLSearchParams::parse("a=%20b+c&d&=e&f=%zz").entries(), pairs(&[("a", " b c"), ("d", ""), ("", "e"), ("f", "%zz")]));
    // new URLSearchParams([["x", "1"], ["y", "2"]]).toString()  →  "x=1&y=2"
    assert_eq!(URLSearchParams::from_pairs([("x", "1"), ("y", "2")]).to_string(), "x=1&y=2");
}

// const p = new URLSearchParams(); p.append("a b", "c&d=e/é~*'()!"); p.append("x", "1"); p.append("a b", "2"); p.set("a b", "3");
// p.toString(), [...p]  →  "a+b=3&x=1", [["a b","3"],["x","1"]]
// p.delete("x", "2"); p.delete("x", "1"); p.toString()  →  "a+b=3"
#[test]
fn params_writing() {
    let p = URLSearchParams::new();
    p.append("a b", "c&d=e/é~*'()!");
    p.append("x", "1");
    p.append("a b", "2");
    p.set("a b", "3");
    assert_eq!(p.to_string(), "a+b=3&x=1");
    assert_eq!(p.entries(), pairs(&[("a b", "3"), ("x", "1")]));
    p.delete("x", Some("2"));
    p.delete("x", Some("1"));
    assert_eq!(p.to_string(), "a+b=3");
    // const p = new URLSearchParams(); p.append("k", "c&d=e/é~*'()! +"); p.toString()  →  (encoded as below)
    let q = URLSearchParams::new();
    q.append("k", "c&d=e/é~*'()!");
    assert_eq!(q.to_string(), "k=c%26d%3De%2F%C3%A9%7E*%27%28%29%21");
}

// const p = new URLSearchParams("b=1&a=2&😀=3&�=4&a=0"); p.sort(); [...p.keys()]  →  "a","a","b","😀","�" (UTF-16 order)
// const p = new URLSearchParams("a=1&b=2"); p.forEach((v, k) => { seen.push(k + v); if (k === "a") p.append("c", "3") })
//   →  "a1","b2","c3"
#[test]
fn params_sort_and_for_each() {
    let p = URLSearchParams::parse("b=1&a=2&😀=3&\u{FFFD}=4&a=0");
    p.sort();
    assert_eq!(p.keys(), s(&["a", "a", "b", "😀", "\u{FFFD}"]));
    assert_eq!(p.values(), s(&["2", "0", "1", "3", "4"]));
    let p = URLSearchParams::parse("a=1&b=2");
    let mut seen = vec![];
    p.for_each(|v, k| { seen.push(format!("{k}{v}")); if k == "a" { p.append("c", "3") } });
    assert_eq!(seen, s(&["a1", "b2", "c3"]));
}

// ---- encodeURIComponent and kin

// const s = "a b/é?&=+@:$,;#~*'()!😀"; encodeURIComponent(s), encodeURI(s)
//   →  "a%20b%2F%C3%A9%3F%26%3D%2B%40%3A%24%2C%3B%23~*'()!%F0%9F%98%80", "a%20b/%C3%A9?&=+@:$,;#~*'()!%F0%9F%98%80"
// encodeURIComponent("a+b@c:d$e").replace(/%(2B|40|3A|24|26|2C|3B|3D)/g, (m) => decodeURIComponent(m))  →  "a+b@c:d$e"
// decodeURIComponent("%E2%82%AC%20x"), decodeURI("%3B%2F%E2%82%AC%23"), decodeURIComponent("%41%62")  →  "€ x", "%3B%2F€%23", "Ab"
// decodeURIComponent of "%E2%82", "%zz", "%C0%80", "%ED%A0%80"  →  URIError each
#[test]
fn uri_encoding() {
    let t = "a b/é?&=+@:$,;#~*'()!😀";
    assert_eq!(encode_uri_component(t), "a%20b%2F%C3%A9%3F%26%3D%2B%40%3A%24%2C%3B%23~*'()!%F0%9F%98%80");
    assert_eq!(encode_uri(t), "a%20b/%C3%A9?&=+@:$,;#~*'()!%F0%9F%98%80");
    let r = re("%(2B|40|3A|24|26|2C|3B|3D)", "g");
    assert_eq!(r.replace_with(&encode_uri_component("a+b@c:d$e"), |m| decode_uri_component(m.as_str()).unwrap()), "a+b@c:d$e");
    assert_eq!(decode_uri_component("%E2%82%AC%20x").unwrap(), "€ x");
    assert_eq!(decode_uri("%3B%2F%E2%82%AC%23").unwrap(), "%3B%2F€%23");
    assert_eq!(decode_uri_component("%41%62").unwrap(), "Ab");
    for bad in ["%E2%82", "%zz", "%C0%80", "%ED%A0%80"] { assert_eq!(name(decode_uri_component(bad)), "URIError", "{bad}") }
}

// ---- RegExp

// const r = /^\/(\d+)\/?$/; r.test("/12/"), r.exec("/12/"), r.test("/x/")  →  true, index 0 ["/12/","12"], false
#[test]
fn regexp_exec_and_test() {
    let r = re(r"^\/(\d+)\/?$", "");
    assert!(r.test("/12/"));
    assert_eq!(r.exec("/12/"), Some(m(0, &[Some("/12/"), Some("12")], &[])));
    assert!(!r.test("/x/"));
    // const r = /a(\d)/g; while ((m = r.exec("a1 a2 a3")) !== null) seen.push([m.index, m[1], r.lastIndex]); r.lastIndex
    //   →  [0,"1",2],[3,"2",5],[6,"3",8]; 0
    let r = re(r"a(\d)", "g");
    let mut seen = vec![];
    while let Some(x) = r.exec("a1 a2 a3") { seen.push((x.index, x.get(1).unwrap().to_string(), r.last_index())) }
    assert_eq!(seen, vec![(0, "1".into(), 2), (3, "2".into(), 5), (6, "3".into(), 8)]);
    assert_eq!(r.last_index(), 0);
    // const r = /a/y; r.lastIndex = 1; r.test("ba"), r.lastIndex, r.test("ba"), r.lastIndex  →  true, 2, false, 0
    let r = re("a", "y");
    r.set_last_index(1);
    assert!(r.test("ba"));
    assert_eq!(r.last_index(), 2);
    assert!(!r.test("ba"));
    assert_eq!(r.last_index(), 0);
    // /(?<y>\d{4})-(?<m>\d\d)(-(?<d>\d\d))?/.exec("on 2024-05")  →  index 3, ["2024-05","2024","05",undefined,undefined],
    //   groups {y:"2024", m:"05", d:undefined}
    let x = re(r"(?<y>\d{4})-(?<m>\d\d)(-(?<d>\d\d))?", "").exec("on 2024-05").unwrap();
    assert_eq!(x, m(3, &[Some("2024-05"), Some("2024"), Some("05"), None, None], &[("y", Some("2024")), ("m", Some("05")), ("d", None)]));
    assert_eq!(x.name("y"), Some("2024"));
}

// "😀a".match(/a/).index, /^b/m.test("a\nb"), /B/i.test("abc"), /(a)\1/.test("aa"), "$12 €3".match(/(?<=\$)\d+/)[0],
// /./s.test("\n"), /./.test("\n")  →  2, true, true, true, "12", true, false
#[test]
fn regexp_semantics() {
    assert_eq!(re("a", "").exec("😀a").unwrap().index, 2);
    assert!(re("^b", "m").test("a\nb"));
    assert!(re("B", "i").test("abc"));
    assert!(re(r"(a)\1", "").test("aa"));
    assert_eq!(re(r"(?<=\$)\d+", "").exec("$12 €3").unwrap().as_str(), "12");
    assert!(re(".", "s").test("\n"));
    assert!(!re(".", "").test("\n"));
}

// "John Smith".replace(/(\w+)\s(\w+)/, "$2, $1"), "abc".replace(/b/, "[$&|$`|$'|$$|$1|$0]"), "ab".replace(/(a)(b)/, "$10-$01-$3"),
// "2024-05".replace(/(?<y>\d+)-(?<m>\d+)/, "$<m>/$<y>/$<z>"), "x".replace(/x/, "$<y>")
//   →  "Smith, John", "a[b|a|c|$|$1|$0]c", "a0-a-$3", "05/2024/", "$<y>"
// "a-b-c".replace(/-/g, () => "+"), "abc".replace(/x*/g, "-"), "aaa".replace(/a/gy, "b"), "😀😀".replace(/(?:)/gu, "-"),
// "😀".replace(/(?:)/g, "-").length  →  "a+b+c", "-a-b-c-", "bbb", "-😀-😀-", 5
// const r = /\d/g; "1a2".replace(r, "x"), r.lastIndex  →  "xax", 0
#[test]
fn regexp_replace() {
    assert_eq!(re(r"(\w+)\s(\w+)", "").replace("John Smith", "$2, $1"), "Smith, John");
    assert_eq!(re("b", "").replace("abc", "[$&|$`|$'|$$|$1|$0]"), "a[b|a|c|$|$1|$0]c");
    assert_eq!(re("(a)(b)", "").replace("ab", "$10-$01-$3"), "a0-a-$3");
    assert_eq!(re(r"(?<y>\d+)-(?<m>\d+)", "").replace("2024-05", "$<m>/$<y>/$<z>"), "05/2024/");
    assert_eq!(re("x", "").replace("x", "$<y>"), "$<y>");
    assert_eq!(re("-", "g").replace_with("a-b-c", |_| "+".into()), "a+b+c");
    assert_eq!(re("x*", "g").replace("abc", "-"), "-a-b-c-");
    assert_eq!(re("a", "gy").replace("aaa", "b"), "bbb");
    assert_eq!(re("(?:)", "gu").replace("😀😀", "-"), "-😀-😀-");
    // (without `u`, the empty matches fall between a surrogate pair's halves: not text Rust can hold, so the length)
    assert_eq!(re("(?:)", "g").replace_with("😀", |_| "-".into()).encode_utf16().filter(|&c| c == '-' as u16).count(), 3);
    let r = re(r"\d", "g");
    assert_eq!(r.replace("1a2", "x"), "xax");
    assert_eq!(r.last_index(), 0);
}

// "a?b#c".split(/[?#]/, 1), "a  b\tc".split(/\s+/), "abc".split(/(b)/), "a,b".split(/(x)?,/), "".split(/x/), "".split(/(?:)/),
// "ab".split(/(?:)/), "a1b2c".split(/\d/, 2), "😀x".split(/(?:)/u).length, "😀x".split(/(?:)/).length
//   →  ["a"], ["a","b","c"], ["a","b","c"], ["a",undefined,"b"], [""], [], ["a","b"], ["a","b"], 2, 3
#[test]
fn regexp_split() {
    assert_eq!(re("[?#]", "").split("a?b#c", Some(1)), opts(&[Some("a")]));
    assert_eq!(re(r"\s+", "").split("a  b\tc", None), opts(&[Some("a"), Some("b"), Some("c")]));
    assert_eq!(re("(b)", "").split("abc", None), opts(&[Some("a"), Some("b"), Some("c")]));
    assert_eq!(re("(x)?,", "").split("a,b", None), opts(&[Some("a"), None, Some("b")]));
    assert_eq!(re("x", "").split("", None), opts(&[Some("")]));
    assert_eq!(re("(?:)", "").split("", None), opts(&[]));
    assert_eq!(re("(?:)", "").split("ab", None), opts(&[Some("a"), Some("b")]));
    assert_eq!(re(r"\d", "").split("a1b2c", Some(2)), opts(&[Some("a"), Some("b")]));
    assert_eq!(re("(?:)", "u").split("😀x", None).len(), 2);
    assert_eq!(re("(?:)", "").split("😀x", None).len(), 3);
}

// new RegExp("a/b").source, new RegExp("").source, new RegExp("[/]").source, new RegExp("\n").source,
// new RegExp("x", "yg").flags, new RegExp("\\/").source, String(/a\/b/gi)  →  "a\/b", "(?:)", "[/]", "\n" (escaped), "gy", "\/", "/a\/b/gi"
// new RegExp("("), new RegExp("x", "gg"), new RegExp("x", "uv"), new RegExp("x", "q"), new RegExp("[z-a]")  →  SyntaxError each
#[test]
fn regexp_source_flags_errors() {
    assert_eq!(re("a/b", "").source(), r"a\/b");
    assert_eq!(re("", "").source(), "(?:)");
    assert_eq!(re("[/]", "").source(), "[/]");
    assert_eq!(re("\n", "").source(), r"\n");
    assert_eq!(re("x", "yg").flags(), "gy");
    assert_eq!(re(r"\/", "").source(), r"\/");
    assert_eq!(re(r"a\/b", "gi").to_string(), r"/a\/b/gi");
    for (p, f) in [("(", ""), ("x", "gg"), ("x", "uv"), ("x", "q"), ("[z-a]", "")] { assert_eq!(name(RegExp::new(p, f)), "SyntaxError", "{p} {f}") }
}

// const r = /a(\d)/g; r.lastIndex = 2; [..."a1 a2".matchAll(r)] → [3,"2"]; r.lastIndex → 2; [..."a".matchAll(/a/)] → TypeError
#[test]
fn regexp_match_all() {
    let r = re(r"a(\d)", "g");
    r.set_last_index(2);
    let all = r.match_all("a1 a2").unwrap();
    assert_eq!(all.iter().map(|x| (x.index, x.get(1).unwrap().to_string())).collect::<Vec<_>>(), vec![(3, "2".into())]);
    assert_eq!(r.last_index(), 2);
    assert_eq!(name(re("a", "").match_all("a")), "TypeError");
}
