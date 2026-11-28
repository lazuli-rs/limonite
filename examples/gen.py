"""Writes the Rust card N times, matching evidence/size/gen.py."""
import sys
n = int(sys.argv[1])
o = "use solid::*;\n"
for i in range(n):
    o += f'''
fn card{i}() -> Node {{
    let count = signal(0);
    let text = signal(String::new());
    view! {{
        <div class="card-{i}">
            <h2>"Card number {i}"</h2>
            <button on:click={{move |_| count.update(|c| *c += {i+1})}}>"Add {i+1}"</button>
            <p>"Count: " {{count}}</p>
            <input prop:value={{text}} on:input={{move |e| text.set(e.value())}}/>
            {{show(move || count.get() > {i+3}, || view! {{ <em>"Over {i+3}"</em> }})}}
            <ul>{{each(move || 0..count.get() % 5, move |k| view! {{ <li>"Row " {{k}} " of {i}: " {{text}}</li> }})}}</ul>
        </div>
    }}
}}
'''
o += "\nfn app() -> Node {\n    view! { <main>" + " ".join(f"{{component(card{i})}}" for i in range(n)) + "</main> }\n}\n\nfn main() {\n    mount(app);\n}\n"
open(f"build/web/cards{n}.rs", "w").write(o)
