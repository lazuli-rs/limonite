// Serves build/web, clicks through each page in headless Chrome, and compares what the pages did.
import http from "node:http";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { spawn } from "node:child_process";
const out = path.resolve(import.meta.dirname, "../build/web");
const CHROME = "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome";
const test = `
const w = (ms) => new Promise((r) => setTimeout(r, ms));
for (let i = 0; i < 100 && !document.querySelector("button"); i++) await w(30);
const log = [];
const snap = (d) => log.push([d.querySelector("p").textContent, d.querySelector("em")?.textContent ?? "-", [...d.querySelector("ul").children].map((x) => x.textContent).join(";")].join(" | "));
const cards = document.querySelectorAll("main>div");
for (const d of new Set([cards[0], cards[cards.length - 1]])) {
  const b = d.querySelector("button"), inp = d.querySelector("input");
  const type = async (s) => { inp.value = s; inp.dispatchEvent(new Event("input", { bubbles: true })); await w(30); };
  log.push(d.className + " " + d.querySelector("h2").textContent + " " + b.textContent);
  snap(d);
  for (let i = 0; i < 7; i++) { b.click(); await w(10); snap(d); }
  await type("h\\u00e9\\ud83d\\ude00"); snap(d); log.push("input=" + inp.value);
  b.click(); await w(10); snap(d);
  await type(""); snap(d);
}
await fetch("/result", { method: "POST", body: JSON.stringify({ cards: cards.length, log }) });
`;
const run = (name) => new Promise((resolve, reject) => {
  const srv = http.createServer((q, r) => {
    if (q.url === "/result") { let s = ""; q.on("data", (c) => (s += c)); q.on("end", () => { r.end(); chrome.kill(); srv.close(); clearTimeout(timer); resolve(JSON.parse(s)); }); return; }
    if (q.url === "/") { r.setHeader("content-type", "text/html; charset=utf-8"); r.end(`<!doctype html><meta charset=utf-8><body><div id=app></div><script type=module src=/app.js></script><script type=module>${test}</script>`); return; }
    if (q.url === "/app.js") { r.setHeader("content-type", "text/javascript"); r.end(fs.readFileSync(path.join(out, name + ".min.js"))); return; }
    r.statusCode = 404; r.end();
  });
  let chrome, err = "", timer;
  srv.listen(0, "127.0.0.1", () => {
    chrome = spawn(CHROME, ["--headless=new", "--disable-gpu", "--no-first-run", "--enable-logging=stderr", "--user-data-dir=" + fs.mkdtempSync(path.join(os.tmpdir(), "cards-")), `http://127.0.0.1:${srv.address().port}/`]);
    chrome.stderr.on("data", (c) => (err += c));
    timer = setTimeout(() => { chrome.kill(); srv.close(); reject(new Error(name + " gave no result: " + (err.match(/CONSOLE[^\n]*/g) ?? []).slice(0, 4).join(" | "))); }, 25000);
  });
});
let bad = 0;
for (const n of [1, 50]) {
  const A = process.argv[2] ?? "rust", B = process.argv[3] ?? "jsx"; // any two bundle names
  const [rust, jsx] = [await run(A + n), await run(B + n)];
  if (rust.cards !== n || jsx.cards !== n || rust.log.length < 12) { bad++; console.log(n, "cards: the page did not do enough to compare", rust.cards, jsx.cards); continue; }
  const i = rust.log.findIndex((x, k) => x !== jsx.log[k]);
  if (i >= 0 || rust.log.length !== jsx.log.length) { bad++; console.log(`${n} cards: differ at step ${i}\n  rust ${rust.log[i]}\n  jsx  ${jsx.log[i]}`); }
  else console.log(`${n} card(s): ${A} and ${B} identical over ${rust.log.length} steps`);
  if (n === 1 && !process.argv[2]) console.log(rust.log.map((x) => "    " + x).join("\n"));
}
process.exit(bad ? 1 : 0);
