use solid::*;

fn card0() -> Node {
    let count = signal(0);
    let text = signal(String::new());
    view! {
        <div class="card-0">
            <h2>"Card number 0"</h2>
            <button on:click={move |_| count.update(|c| *c += 1)}>"Add 1"</button>
            <p>"Count: " {count}</p>
            <input prop:value={text} on:input={move |e| text.set(e.value())}/>
            {show(move || count.get() > 3, || view! { <em>"Over 3"</em> })}
            <ul>{each(move || 0..count.get() % 5, move |k| view! { <li>"Row " {k} " of 0: " {text}</li> })}</ul>
        </div>
    }
}

fn app() -> Node {
    view! { <main>{component(card0)}</main> }
}

fn main() {
    mount(app);
}
