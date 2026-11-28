import * as sfc from "vue/compiler-sfc"; import fs from "fs"; import { compile } from "svelte/compiler";
const src = fs.readFileSync("vapor1/Card0.vue", "utf8"); const { descriptor } = sfc.parse(src, { filename: "Card0.vue" });
console.log(sfc.compileScript(descriptor, { id: "x", inlineTemplate: true, vapor: true }).content);
console.log("\n======== SVELTE\n" + compile(fs.readFileSync("svelte1/Card0.svelte", "utf8"), { filename: "Card0.svelte", generate: "client" }).js.code);
