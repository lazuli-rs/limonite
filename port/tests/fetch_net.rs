//! (natively, feature `fetch`) `port::fetch` against a small HTTP server on a free local port, in this process: the
//! response's status, headers, body and final URL, redirects, error statuses, several requests in flight at once.
#![cfg(not(limonite))]
use port::fetch::Request;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;

/// Answers each connection on its own thread, then closes it: `/echo` repeats the method, path, content type and
/// body (status 201, a header sent twice); `/slow` the same after 100 ms; `/redirect` sends to `/echo`; anything
/// else is a 404. Lives as long as the test process.
fn server() -> String {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = l.local_addr().unwrap();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let Ok(mut s) = s else { continue };
            std::thread::spawn(move || {
                let mut r = BufReader::new(s.try_clone().unwrap());
                let mut line = String::new();
                r.read_line(&mut line).unwrap();
                let (method, path) = { let mut p = line.split_whitespace(); (p.next().unwrap().to_string(), p.next().unwrap().to_string()) };
                let (mut len, mut ctype) = (0usize, String::new());
                loop {
                    let mut h = String::new();
                    r.read_line(&mut h).unwrap();
                    if h.trim().is_empty() { break }
                    let (k, v) = h.split_once(':').unwrap();
                    match k.to_ascii_lowercase().as_str() { "content-length" => len = v.trim().parse().unwrap(), "content-type" => ctype = v.trim().into(), _ => {} }
                }
                let mut body = vec![0; len];
                r.read_exact(&mut body).unwrap();
                let body = String::from_utf8(body).unwrap();
                if path == "/slow" { std::thread::sleep(std::time::Duration::from_millis(100)) }
                let (status, extra, out) = match path.as_str() {
                    "/echo" | "/slow" => ("201 Created", "X-Seen: one\r\nx-seen: two\r\n".to_string(), format!("{method} {path} {ctype} {body}")),
                    "/redirect" => ("302 Found", "Location: /echo\r\n".to_string(), String::new()),
                    _ => ("404 Not Found", String::new(), "nope".to_string()),
                };
                let _ = write!(s, "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n{extra}\r\n{out}", out.len());
            });
        }
    });
    format!("http://{addr}")
}

#[test]
fn round_trip() {
    let base = server();
    port::test_async(async move {
        let r = port::fetch(&Request::new(&format!("{base}/echo")).method("POST").header("Content-Type", "application/json").body("{\"a\":1}")).await.unwrap();
        assert_eq!((r.status, r.status_text.as_str(), r.ok()), (201, "Created", true));
        assert_eq!(r.body, "POST /echo application/json {\"a\":1}");
        assert_eq!(r.headers.get("x-seen"), Some("one, two"), "a repeated header is joined, as JS's Headers does");
        assert_eq!(r.url, format!("{base}/echo"));

        let r = port::fetch(&Request::new(&format!("{base}/redirect"))).await.unwrap();
        assert_eq!((r.status, r.body.as_str()), (201, "GET /echo  "), "a redirect is followed");
        assert_eq!(r.url, format!("{base}/echo"), "the final URL");

        let r = port::fetch(&Request::new(&format!("{base}/missing"))).await.unwrap();
        assert_eq!((r.status, r.ok(), r.body.as_str()), (404, false, "nope"), "an error status is a response");
    })
}

#[test]
fn concurrent_requests_settle_in_finishing_order() {
    let base = server();
    port::test_async(async move {
        let order = std::rc::Rc::new(std::cell::RefCell::new(vec![]));
        let (a, b) = (order.clone(), order.clone());
        let slow = port::fetch(&Request::new(&format!("{base}/slow")).method("PUT").body("s"))
            .then_ok(move |r| { a.borrow_mut().push(r.body); Ok(port::Next::Value(())) });
        let fast = port::fetch(&Request::new(&format!("{base}/echo")).method("DELETE"))
            .then_ok(move |r| { b.borrow_mut().push(r.body); Ok(port::Next::Value(())) });
        slow.await.unwrap();
        fast.await.unwrap();
        assert_eq!(*order.borrow(), ["DELETE /echo  ", "PUT /slow text/plain;charset=UTF-8 s"]);
    })
}

#[test]
fn https_without_tls_feature_says_so() {
    if cfg!(feature = "fetch-tls") { return }
    port::test_async(async {
        let e = port::fetch(&Request::new("https://127.0.0.1:1/")).await.unwrap_err();
        assert!(format!("{e:?}").contains("fetch-tls"), "{e:?}");
    })
}
