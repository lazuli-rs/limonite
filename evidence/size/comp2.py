import sys,collections,re,subprocess
sys.argv=sys.argv
src=open('comp.py').read().split("    cat=collections")[0]
exec(src+"    return bodies,names,nimp,data\n")
KN=['leptos','leptos_dom','tachys','reactive_graph','reactive_stores','any_spawner','either_of','or_poisoned','hydration_context','throw_error','dioxus','dioxus_core','dioxus_web','dioxus_html','dioxus_signals','dioxus_hooks','dioxus_interpreter_js','dioxus_history','dioxus_document','dioxus_devtools','dioxus_logger','generational_box','serde','serde_json','serde_core','tracing','tracing_core','tracing_subscriber','tracing_wasm','js_sys','web_sys','wasm_bindgen','wasm_bindgen_futures','futures_channel','futures_util','futures_core','alloc','core','std','hashbrown','dlmalloc','slab','slotmap','regex','regex_automata','regex_syntax','aho_corasick','url','idna','rustc_hash','indexmap','send_wrapper','parking_lot','once_cell','main']
for p in sys.argv[1:]:
    bodies,names,nimp,data=run(p)
    nm=[names.get(i+nimp,'?') for i in range(len(bodies))]
    dm=subprocess.run(['./wb/bin/rustfilt'],input='\n'.join(nm),capture_output=True,text=True).stdout.split('\n')
    cat=collections.Counter();tot=0;other=collections.Counter()
    for n,l in zip(dm,bodies):
        if 'wbindgen_describe' in n or '__describe' in n: cat['(wasm-bindgen descriptors, removed later)']+=l;continue
        tot+=l
        m=re.search(r'([A-Za-z_][A-Za-z0-9_]*)(?:\[[0-9a-f]+\])?::',n)
        # for impls "<T as Trait>": first crate path wins
        c=m.group(1) if m else n[:24]
        cat[c]+=l
    print(p.split('/')[-1],'code without descriptors',tot,'data',data)
    for k,v in cat.most_common(22):print('  %-42s %7d %4.1f%%'%(k,v,100*v/tot))
