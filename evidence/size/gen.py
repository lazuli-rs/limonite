import sys,os
def wr(p,s):
    os.makedirs(os.path.dirname(p),exist_ok=True); open(p,'w').write(s)
N=int(sys.argv[1]); R=range(N)
# ---------- solid
o='import {createSignal,Show,For} from "solid-js";\nimport {render} from "@solidjs/web";\n'
for i in R: o+=f'''function Card{i}(){{const [c,setC]=createSignal(0);const [t,setT]=createSignal("");
return <div class="card-{i}"><h2>Card number {i}</h2><button onClick={{()=>setC(x=>x+{i+1})}}>Add {i+1}</button><p>Count: {{c()}}</p>
<input value={{t()}} onInput={{e=>setT(e.currentTarget.value)}}/><Show when={{c()>{i+3}}}><em>Over {i+3}</em></Show>
<ul><For each={{Array.from({{length:c()%5}},(_,k)=>k)}}>{{k=><li>Row {{k}} of {i}: {{t()}}</li>}}</For></ul></div>}}\n'''
o+='function App(){return <main>'+''.join(f'<Card{i}/>' for i in R)+'</main>}\nrender(()=><App/>,document.body);\n'
wr(f'src/solid{N}.jsx',o)
# ---------- react / preact
for name,imp,mount in [('react','import {useState} from "react";\nimport {createRoot} from "react-dom/client";\n','createRoot(document.getElementById("r")).render(<App/>);'),('preact','import {render} from "preact";\nimport {useState} from "preact/hooks";\n','render(<App/>,document.body);')]:
    o=imp
    ev='onChange' if name=='react' else 'onInput'
    for i in R: o+=f'''function Card{i}(){{const [c,setC]=useState(0);const [t,setT]=useState("");
return <div className="card-{i}"><h2>Card number {i}</h2><button onClick={{()=>setC(x=>x+{i+1})}}>Add {i+1}</button><p>Count: {{c}}</p>
<input value={{t}} {ev}={{e=>setT(e.currentTarget.value)}}/>{{c>{i+3}&&<em>Over {i+3}</em>}}
<ul>{{Array.from({{length:c%5}},(_,k)=><li key={{k}}>Row {{k}} of {i}: {{t}}</li>)}}</ul></div>}}\n'''
    o+='function App(){return <main>'+''.join(f'<Card{i}/>' for i in R)+f'</main>}}\n{mount}\n'
    wr(f'src/{name}{N}.jsx',o)
# ---------- svelte
for i in R: wr(f'src/svelte{N}/Card{i}.svelte',f'''<script>let c=$state(0);let t=$state("");</script>
<div class="card-{i}"><h2>Card number {i}</h2><button onclick={{()=>c+={i+1}}}>Add {i+1}</button><p>Count: {{c}}</p>
<input bind:value={{t}}/>{{#if c>{i+3}}}<em>Over {i+3}</em>{{/if}}
<ul>{{#each Array.from({{length:c%5}},(_,k)=>k) as k (k)}}<li>Row {{k}} of {i}: {{t}}</li>{{/each}}</ul></div>''')
wr(f'src/svelte{N}/App.svelte','<script>'+''.join(f'import Card{i} from "./Card{i}.svelte";' for i in R)+'</script>\n<main>'+''.join(f'<Card{i}/>' for i in R)+'</main>')
wr(f'src/svelte{N}/main.js','import {mount} from "svelte";import App from "./App.svelte";mount(App,{target:document.body});')
# ---------- leptos
prof='''
[profile.release]
opt-level="z"
lto="fat"
codegen-units=1
panic="abort"
strip=true
[workspace]
'''
o='use leptos::prelude::*;\n'
for i in R: o+=f'''#[component]
fn Card{i}() -> impl IntoView {{
 let (c,set_c)=signal(0i32); let (t,set_t)=signal(String::new());
 view! {{ <div class="card-{i}"><h2>"Card number {i}"</h2><button on:click=move |_| set_c.update(|x| *x+={i+1})>"Add {i+1}"</button><p>"Count: " {{c}}</p>
 <input prop:value=t on:input=move |e| set_t.set(event_target_value(&e))/><Show when=move || (c.get()>{i+3})><em>"Over {i+3}"</em></Show>
 <ul><For each=move || 0..(c.get()%5) key=|k| *k children=move |k| view!{{ <li>"Row " {{k}} " of {i}: " {{t}}</li> }}/></ul></div> }}
}}
'''
o+='#[component]\nfn App() -> impl IntoView { view!{ <main>'+''.join(f'<Card{i}/>' for i in R)+'</main> } }\nfn main(){ leptos::mount::mount_to_body(App); }\n'
wr(f'leptos{N}/src/main.rs',o); wr(f'leptos{N}/Cargo.toml',f'[package]\nname="leptos{N}"\nversion="0.1.0"\nedition="2021"\n[dependencies]\nleptos={{version="=0.8.23",features=["csr"]}}\n'+prof)
# ---------- dioxus
o='use dioxus::prelude::*;\n'
for i in R: o+=f'''#[component]
fn Card{i}() -> Element {{
 let mut c=use_signal(||0i32); let mut t=use_signal(String::new);
 rsx! {{ div {{ class:"card-{i}", h2 {{ "Card number {i}" }} button {{ onclick: move |_| c+={i+1}, "Add {i+1}" }} p {{ "Count: {{c}}" }}
 input {{ value:"{{t}}", oninput: move |e| t.set(e.value()) }} if c()>{i+3} {{ em {{ "Over {i+3}" }} }}
 ul {{ for k in 0..(c()%5) {{ li {{ key:"{{k}}", "Row {{k}} of {i}: {{t}}" }} }} }} }} }}
}}
'''
o+='fn App() -> Element { rsx!{ main { '+' '.join(f'Card{i} {{}}' for i in R)+' } } }\nfn main(){ dioxus::launch(App); }\n'
wr(f'dioxus{N}/src/main.rs',o); wr(f'dioxus{N}/Cargo.toml',f'[package]\nname="dioxus{N}"\nversion="0.1.0"\nedition="2021"\n[dependencies]\ndioxus={{version="=0.7.10",default-features=false,features=["web","macro","html","signals","hooks","launch"]}}\n'+prof)
