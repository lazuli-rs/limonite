// A card that loads data when clicked: #[js::async_fn] with Solid signals.
use js::{JsValue, Promise};
use solid::*;
use std::cell::Cell;
use std::rc::Rc;

unsafe extern "C" {
    #[link_name = "js:= fetch($0).then((r) => (r.ok ? r.text() : Promise.reject(new Error(r.status + ' ' + r.statusText))))"]
    safe fn fetch_text(url: &str) -> JsValue;
    #[link_name = "js:= String($0)"]
    safe fn to_string(v: JsValue) -> String;
    #[link_name = "js:= String($0.message)"]
    safe fn message(e: JsValue) -> String;
}

#[js::async_fn]
async fn load(n: u32, latest: Rc<Cell<u32>>, text: Signal<String>, busy: Signal<bool>) {
    busy.set(true);
    let r = Promise::<JsValue>::from_js(fetch_text(&format!("/data?n={n}"))).settled().await;
    // a later click has started its own request: this answer is stale
    if latest.get() != n { return }
    match r.into_result() {
        Ok(t) => text.set(to_string(t).to_uppercase()),
        Err(e) => text.set(format!("failed: {}", message(e))),
    }
    busy.set(false);
}

fn card() -> Node {
    // which click is newest; a plain counter, since Solid shows signal writes only after it flushes
    let clicks = Rc::new(Cell::new(0u32));
    let text = signal(String::from("nothing yet"));
    let busy = signal(false);
    view! {
        <div class="card">
            <h2>"Loader"</h2>
            <button on:click={move |_| { let k = clicks.get() + 1; clicks.set(k); let _ = load(k, clicks.clone(), text, busy); }}>"Load"</button>
            <p>{text}</p>
            {show(move || busy.get(), || view! { <em>"Loading"</em> })}
        </div>
    }
}

fn main() { mount(card); }
