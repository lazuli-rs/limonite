// node fuzz/reduce.mjs <found>/<seed>/prog.rs: a smaller program that differs the same way (docs/FUZZ.md), as
// small.rs beside it. Greedy: lines taken away, a block at a time from the end, then one at a time, while the program
// still builds natively and the JS still differs in the same way (kind, and whether only the optimizer is at fault).
import fs from "node:fs";
import path from "node:path";
import { check } from "./run.mjs";

const file = path.resolve(process.argv[2]);
const dir = path.dirname(file), tryFile = path.join(dir, "try.rs");
const first = check(file, false);
// (a native build that fails here, though it ran when the program was found, is likely a machine under load: try again)
if (first.kind === "same" || first.kind === "generator") { console.log(`reduce: ${file} doesn't differ (${first.kind}${first.detail ? ": " + first.detail.split("\n")[0] : ""})`); process.exit(1); }
const want = (r) => r.kind === first.kind && r.optimizer === first.optimizer;
let lines = fs.readFileSync(file, "utf8").split("\n");
let tries = 0;
const still = (ls) => { fs.writeFileSync(tryFile, ls.join("\n")); tries++; return want(check(tryFile, false)); };
for (let size = Math.max(1, lines.length >> 2); size >= 1; size = size >> 1) {
  let changed = true;
  while (changed) {
    changed = false;
    for (let at = lines.length - size; at >= 0; at -= size) {
      const cand = [...lines.slice(0, at), ...lines.slice(at + size)];
      if (still(cand)) { lines = cand; changed = true; }
    }
  }
  if (size === 1) break;
}
fs.writeFileSync(path.join(dir, "small.rs"), lines.join("\n"));
fs.rmSync(tryFile, { force: true });
for (const f of fs.readdirSync(dir)) if (/^try\./.test(f)) fs.rmSync(path.join(dir, f), { force: true });
console.log(`reduce: ${lines.length} lines (${tries} tries) in ${path.join(dir, "small.rs")}: ${first.kind}${first.optimizer ? " (only with the optimizer)" : ""}`);
