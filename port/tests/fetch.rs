//! Building requests: `Request::prepare` is JS's `new Request(url, init)`, against what Node gives for the same JS
//! (each test quotes the JS and Node's output). Runs natively (`cargo test`) and compiled to JS (`limonite test`): on the
//! web the JS `Request` itself does the work, natively port's own checks. The network is tested natively in
//! `fetch_net.rs` (a web test has no server to reach inside `limonite test`), but a failure is the same on both.
use port::fetch::{Headers, Request};

fn show(r: &Request) -> String {
    match r.prepare() {
        Ok(p) => {
            let mut s = format!("{} {}", p.method, p.url);
            for (k, v) in p.headers.entries() { s += &format!(" [{k}: {v}]") }
            s
        }
        Err(_) => "TypeError".into(),
    }
}

// new Request("http://Example.COM:80", { method: "post", headers: [["X-B", " two "], ["x-a", "1"], ["X-A", "2"]], body: "hi" })
//   → POST http://example.com/ [["content-type","text/plain;charset=UTF-8"],["x-a","1, 2"],["x-b","two"]]
#[test]
fn normalizes_like_js() {
    let r = Request::new("http://Example.COM:80").method("post").header("X-B", " two ").header("x-a", "1").header("X-A", "2").body("hi");
    assert_eq!(show(&r), "POST http://example.com/ [content-type: text/plain;charset=UTF-8] [x-a: 1, 2] [x-b: two]");
    assert_eq!(r.prepare().unwrap().body.as_deref(), Some("hi"));
}

// new Request("http://example.com/a b?q=ä#frag", { method: "patch", body: "x", headers: [["Content-Type", "application/json"]] })
//   → patch http://example.com/a%20b?q=%C3%A4#frag [["content-type","application/json"]]
// new Request("https://example.com:8443/p", { method: "Delete" })  → DELETE https://example.com:8443/p []
#[test]
fn methods_urls_and_content_type() {
    let r = Request::new("http://example.com/a b?q=ä#frag").method("patch").body("x").header("Content-Type", "application/json");
    assert_eq!(show(&r), "patch http://example.com/a%20b?q=%C3%A4#frag [content-type: application/json]");
    assert_eq!(show(&Request::new("https://example.com:8443/p").method("Delete")), "DELETE https://example.com:8443/p");
    // new Request("http://127.0.0.1:3000/api/todos/../todos/./7?page=2&limit=10").url
    //   → http://127.0.0.1:3000/api/todos/7?page=2&limit=10
    assert_eq!(show(&Request::new("http://127.0.0.1:3000/api/todos/../todos/./7?page=2&limit=10")), "GET http://127.0.0.1:3000/api/todos/7?page=2&limit=10");
}

// each throws a TypeError in Node:
// new Request("http://example.com/", { method: "GET", body: "x" }); { method: "CONNECT" }; { method: "bad method" };
// { headers: [["bad name", "v"]] }; { headers: [["x", "a\nb"]] }; new Request("http://");
#[test]
fn refuses_like_js() {
    let base = || Request::new("http://example.com/");
    for r in [base().body("x"), base().method("CONNECT"), base().method("bad method"), base().header("bad name", "v"), base().header("x", "a\nb"), Request::new("http://")] {
        assert_eq!(show(&r), "TypeError");
    }
}

// new Headers([["B", "1"], ["a", "2"], ["b", "3"], ["Set-Cookie", "x"], ["set-cookie", "y"]]) iterates as
//   [["a","2"],["b","1, 3"],["set-cookie","x"],["set-cookie","y"]]; .get("B") → "1, 3"
#[test]
fn headers_order() {
    let mut h = Headers::new();
    for (k, v) in [("B", "1"), ("a", "2"), ("b", "3"), ("Set-Cookie", "x"), ("set-cookie", "y")] { h.append(k, v).unwrap() }
    let got: Vec<String> = h.entries().iter().map(|(k, v)| format!("{k}={v}")).collect();
    assert_eq!(got, ["a=2", "b=1, 3", "set-cookie=x", "set-cookie=y"]);
    assert_eq!(h.get("B"), Some("1, 3"));
}

// fetch("http://127.0.0.1:1/") rejects with a TypeError (nothing listens on port 1); so does a request JS refuses
#[cfg(any(limonite, feature = "fetch"))]
#[test]
fn network_failure_rejects() {
    port::test_async(async {
        assert!(port::fetch(&Request::new("http://127.0.0.1:1/")).await.is_err());
        assert!(port::fetch(&Request::new("http://example.com/").body("x")).await.is_err());
    })
}
