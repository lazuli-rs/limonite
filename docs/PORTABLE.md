# Portable types: one source, each target's own representation

Status: design only. Nothing here compiles yet.

## The problem

Plain Rust compiled to JS keeps Rust's meaning: `String` is UTF-8, `HashMap` is std's hash table, `async fn` is a lazy
future. This backend emulates those faithfully, but the emulation is not what a JS programmer would write: a `String` that
crosses into the DOM is re-encoded, a `HashMap` carries its own hashing, and Rust futures need an executor. The ideal JS
uses JS strings, `Map` and promises. Those don't exist natively, and `cfg` at every use would bury the code.

## The approach

A small crate of portable types (called `port` here): `Str`, `Map`, `Task`, `join_all`, `http`. Each has **one contract**,
chosen so that **each target's native representation already satisfies it**, and one implementation per target behind
`cfg` *inside the crate only*. Application code uses ordinary Rust plus these types; it has no `cfg` and no macro, and it
means the same on every target because the contract is all it can observe. std is not changed.

Three tools for choosing a contract:
* **Leave unspecified** what may differ and nobody should depend on: iteration order, hash values, the units of a
  position.
* **Pick the behaviour that is cheap on both**: insertion order is cheap for JS `Map`, but costs `HashMap`; "unspecified
  order" is free for both. Tasks that start when created are JS's behaviour, and cheap natively with a local spawn.
* **Name the intent** where the difference matters: no `len()`, but `len_utf8()` and `len_utf16()`; the cost shows where
  the need is.

Other layers stay as they are: plain Rust for logic; macros only for declarative parts (`view!`, server functions); `cfg`
only in boundary code (the wasm-bindgen-style drop-ins).

Prior art to check before committing (from memory, not yet verified against their documentation): Kotlin Multiplatform's
`expect`/`actual` declarations, where Kotlin/JS's `String` is a JS string; Swift's `String`, which on Apple platforms can be
backed by a UTF-16 `NSString` or by UTF-8 with one observable meaning, because its indices are opaque `String.Index`
values. A `Platform` trait with associated types (as in embedded-hal, or the renderer traits in Leptos and Dioxus) is the
alternative to a `cfg` alias where both implementations are needed in one build: testing portable code with JS behaviour
natively, or server and client code compiled together.

## Example: search-box suggestions

Uses strings (normalizing what was typed), async (fetching), a map (a cache per query) and tasks (prefetching
concurrently).

### Written once

```rust
use port::{http, join_all, Map, Str, Task};
use std::{cell::RefCell, rc::Rc};

/// Suggestions for a search box, fetched once per distinct query.
#[derive(Clone, Default)]
pub struct Suggest {
    cache: Rc<RefCell<Map<Str, Vec<Str>>>>,
}

impl Suggest {
    pub async fn lookup(&self, typed: &Str) -> Result<Vec<Str>, http::Error> {
        let q = typed.trim().to_ascii_lowercase();
        if q.is_empty() {
            return Ok(Vec::new());
        }
        if let Some(hit) = self.cache.borrow().get(&q) {
            return Ok(hit.clone());
        }
        let url = Str::from(format!("/api/suggest?q={}", q.url_encoded()));
        let body = http::get_text(&url).await?;
        let words: Vec<Str> = body.lines().filter(|w| !w.is_empty()).take(8).collect();
        self.cache.borrow_mut().insert(q, words.clone());
        Ok(words)
    }

    /// Warms the cache for common queries, all at once.
    pub async fn prefetch(&self, queries: &[&str]) {
        let tasks: Vec<Task<_>> = queries
            .iter()
            .map(|q| {
                let me = self.clone();
                let q = Str::from(*q);
                Task::spawn(async move { me.lookup(&q).await })
            })
            .collect();
        join_all(tasks).await; // failures are fine: a later lookup retries
    }
}
```

`Vec`, `Result`, `Rc`, `RefCell` and `format!` are std. `Str` has no `len()`.

### What it should compile to as JS

In the style the backend emits today (`Result` and `Vec` are its classes).

```js
import { $trim, $asciiLower, $lines, $fetchText, $borrowFail, Vec, Result } from "./rt.js";

class Suggest {
  constructor(cache) { this.cache = cache; } // Rc<RefCell<Map>>: { strong, borrow, value }
}

// awaited where it is called, so a plain async function: no executor
async function Suggest$lookup(self, typed) {
  const q = $asciiLower($trim(typed));
  if (q === "") return Result.Ok(new Vec([], 0));
  const cell = self.cache;
  if (cell.borrow < 0) $borrowFail();          // RefCell keeps Rust's checks
  const hit = cell.value.get(q);               // Map<Str, _> is a JS Map keyed by JS strings
  if (hit !== undefined) return Result.Ok(hit.$clone());
  const body = await $fetchText(`/api/suggest?q=${encodeURIComponent(q)}`);
  if (body.$tag !== 0 /* Ok */) return Result.Err(body._0);
  const words = [];
  for (const w of $lines(body._0)) {
    if (w === "") continue;
    words.push(w);
    if (words.length === 8) break;
  }
  if (cell.borrow !== 0) $borrowFail();
  cell.value.set(q, new Vec(words.slice(), words.length));
  return Result.Ok(new Vec(words, words.length));
}

async function Suggest$prefetch(self, queries) {
  const tasks = [];
  for (const q of queries) {
    self.cache.strong++;                       // Rc::clone
    tasks.push(Suggest$lookup(self, q));       // Task::spawn: the promise is already running
  }
  await Promise.all(tasks);                    // join_all
}
```

Runtime helpers, each written to the contract:

```js
// Str::trim is Unicode White_Space, as in Rust; JS's trim() also strips U+FEFF, so it is not used
export const $trim = (s) => s.replace(/^\p{White_Space}+|\p{White_Space}+$/gu, "");
export const $asciiLower = (s) => s.replace(/[A-Z]+/g, (c) => c.toLowerCase());
// Rust's lines(): split on \n, drop a trailing \r, no empty last line after a final \n
export function* $lines(s) { const p = s.split("\n"); if (p.at(-1) === "") p.pop(); for (const l of p) yield l.endsWith("\r") ? l.slice(0, -1) : l; }
export const $fetchText = (url) => fetch(url).then(async (r) => (r.ok ? Result.Ok(await r.text()) : Result.Err(r.status)), (e) => Result.Err(0));
```

### Native, with the abstraction peeled back

```rust
use std::collections::HashMap;
use std::{cell::RefCell, rc::Rc};
use percent_encoding::utf8_percent_encode;

#[derive(Clone, Default)]
pub struct Suggest {
    cache: Rc<RefCell<HashMap<String, Vec<String>>>>,  // Map = HashMap, Str = String
}

impl Suggest {
    pub async fn lookup(&self, typed: &String) -> Result<Vec<String>, port::http::Error> {
        let q = typed.trim().to_ascii_lowercase();
        if q.is_empty() {
            return Ok(Vec::new());
        }
        if let Some(hit) = self.cache.borrow().get(&q) {
            return Ok(hit.clone());
        }
        // the same character set encodeURIComponent leaves alone
        let url = format!("/api/suggest?q={}", utf8_percent_encode(&q, port::URI_COMPONENT));
        let body = port::http::get_text(&url).await?;  // an HTTP client on a single-threaded executor
        let words: Vec<String> = body.lines().filter(|w| !w.is_empty()).take(8).map(String::from).collect();
        self.cache.borrow_mut().insert(q, words.clone());
        Ok(words)
    }

    pub async fn prefetch(&self, queries: &[&str]) {
        let tasks: Vec<_> = queries
            .iter()
            .map(|q| {
                let me = self.clone();
                let q = q.to_string();
                tokio::task::spawn_local(async move { me.lookup(&q).await }) // starts now, as on JS
            })
            .collect();
        futures::future::join_all(tasks).await;
    }
}
```

### The contract behind each line

| Written once | Contract | JS | Native |
|---|---|---|---|
| `Map<Str, _>` | iteration order unspecified; keys only of types both sides compare alike | JS `Map` | `HashMap` |
| `trim()` | Unicode `White_Space`, as Rust defines it | regex `\p{White_Space}` | `str::trim` |
| `to_ascii_lowercase()` | ASCII letters only | regex replace | std |
| `url_encoded()` | the character set `encodeURIComponent` leaves alone | `encodeURIComponent` | `percent-encoding` with that set |
| `lines()` | Rust's definition (`\n`, optional `\r`) | `$lines` | `str::lines` |
| `lookup(..).await` | ordinary Rust async | `async function` / `await` | Rust future |
| `Task::spawn` | starts at once, detaches when dropped, single-threaded | calling the async function | `spawn_local` |
| `Rc`, `RefCell`, `Vec`, `Result` | std, Rust semantics | emulated, borrow checks kept | std |

Each row is free on both targets, or costs a small helper on the side whose native behaviour differs (`$trim`).
`Rc` and `RefCell` keep their counters in JS because Rust code can observe them (`Rc::strong_count`, the panic of a
conflicting borrow); an optimizer may drop them where it proves nothing observes them.

The crate keeps every `cfg`:

```rust
#[cfg(limonite)]      pub struct Str(js::JsString);
#[cfg(not(limonite))] pub struct Str(String);
impl Str {
    pub fn trim(&self) -> Str {
        #[cfg(limonite)]      { Str(js::call!("$trim", &self.0)) }
        #[cfg(not(limonite))] { Str(self.0.trim().to_owned()) }
    }
}
```

## What it needs from the backend

* A `JsString` handle type (a JS string held as is) and calls to runtime helpers with it.
* `async fn` awaited where it is called compiled to a JS `async function` without an executor (ASYNC.md stage 2, done
  automatically instead of through `#[js::async_fn]`), and a small executor only for futures that are stored, raced or
  dropped.
* `Map` as a JS `Map` with `Str` and integer keys.

## Open questions

* The exact operation list for `Str`, and positions: an opaque `StrPos`, or ranges only.
* `Str` ordering: code-point order on both (JS's `<` compares UTF-16 units, which differs only when the first difference
  involves a surrogate, so the check is cheap).
* Which key types `Map` allows, and whether it needs an insertion-ordered sibling.
* Unicode version: case mapping and properties come from each target's tables, which may be of different versions.
