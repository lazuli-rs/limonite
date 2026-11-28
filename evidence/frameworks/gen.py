import os
for mode in ["vapor", "vdom"]:
    for n in [1, 50]:
        d = f"{mode}{n}"; os.makedirs(d, exist_ok=True)
        for i in range(n):
            open(f"{d}/Card{i}.vue", "w").write(f'''<script setup{" vapor" if mode == "vapor" else ""}>
import {{ ref }} from "vue";
const c = ref(0);
const t = ref("");
</script>
<template>
<div class="card-{i}"><h2>Card number {i}</h2><button @click="c += {i+1}">Add {i+1}</button><p>Count: {{{{ c }}}}</p><input :value="t" @input="t = $event.currentTarget.value"><em v-if="c > {i+3}">Over {i+3}</em><ul><li v-for="k in Array.from({{ length: c % 5 }}, (_, j) => j)" :key="k">Row {{{{ k }}}} of {i}: {{{{ t }}}}</li></ul></div>
</template>
''')
        imp = "".join(f'import Card{i} from "./Card{i}.vue";\n' for i in range(n))
        open(f"{d}/App.vue", "w").write(f'<script setup{" vapor" if mode == "vapor" else ""}>\n{imp}</script>\n<template><main>' + "".join(f"<Card{i} />" for i in range(n)) + "</main></template>\n")
        open(f"{d}/main.js", "w").write('import { %s as make } from "vue";\nimport App from "./App.vue";\nmake(App).mount("#app");\n' % ("createVaporApp" if mode == "vapor" else "createApp"))
        open(f"{d}/index.html", "w").write('<!doctype html><body><div id="app"></div><script type="module" src="/main.js"></script></body>')
for n in [1, 50]:
    d = f"svelte{n}"; os.makedirs(d, exist_ok=True)
    src = f"../sz/src/svelte{n}"
    for f in os.listdir(src): open(f"{d}/{f}", "w").write(open(f"{src}/{f}").read())
    open(f"{d}/index.html", "w").write('<!doctype html><body><script type="module" src="/main.js"></script></body>')
