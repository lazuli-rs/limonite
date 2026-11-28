use solid::*;
fn app() -> Node {
    let n = signal(0);
    view! { <main><button on:click={move |_| { n.update(|x| *x += 1); n.update(|x| *x += 1); js::log(&format!("after two updates: {}", n.get())); }}>"b"</button><p>{n}</p></main> }
}
fn main() { mount(app); }
