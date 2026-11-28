// Builds web/apps/websys (web-sys through the limonite drop-ins) with `limonite build`, bundles it with Vite, and checks
// it in headless Chrome: the DOM, classes and styles, events, a timer and an animation frame, fetch with a RequestInit,
// canvas pixels, and thread::sleep (a clear panic on the main thread, a real wait in a worker).
import http from "node:http";
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import zlib from "node:zlib";
import { spawn, spawnSync } from "node:child_process";
import { build } from "vite";
const root = path.resolve(import.meta.dirname, "..");
const app = path.join(root, "web/apps/websys");
const b = spawnSync("node", [path.join(root, "bin/limonite.mjs"), "build", "--offline"], { cwd: app, encoding: "utf8" });
if (b.status !== 0) { console.error(b.stderr.split("\n").filter((l) => l.startsWith("error")).join("\n")); process.exit(1); }
const dir = path.join(app, "target/js");
fs.writeFileSync(path.join(dir, "index.html"), '<!doctype html><body><script type="module" src="/websys.js"></script></body>');
await build({ root: dir, logLevel: "error", build: { emptyOutDir: true, outDir: path.join(dir, "dist"), modulePreload: { polyfill: false }, rollupOptions: { output: { entryFileNames: "app.js" } } } });
const bundle = fs.readFileSync(path.join(dir, "dist/app.js"));
console.log(`bundle: ${bundle.length} bytes min, ${zlib.brotliCompressSync(bundle).length} brotli`);
const test = `
const w = (ms) => new Promise((r) => setTimeout(r, ms));
for (let i = 0; i < 100 && !document.querySelector("button"); i++) await w(30);
const log = [], t = (id) => document.querySelector(id)?.textContent;
const m = document.querySelector("#msg");
log.push("start: " + t("#msg") + " | " + m.className + " | " + m.style.color);
document.querySelector("button").click();
document.querySelector("button").click(); log.push("clicked twice: " + t("#msg"));
const i = document.querySelector("input"); i.value = "typed"; i.dispatchEvent(new Event("input")); log.push("input: " + t("#echo"));
log.push("canvas: " + t("#canvas"));
await w(200);
log.push("later: " + t("#timer") + " | " + t("#frame") + " | " + t("#data"));
// thread::sleep's runtime half: a clear panic on the main thread, a real wait in a worker
const rt = await import("/rt.js");
try { rt.$sleep(0n, 1e6); log.push("main-thread sleep: returned"); } catch (e) { log.push("main-thread sleep: " + (e instanceof rt.RustPanic) + " " + e.message.split("\\n")[1]); }
const wk = new Worker(URL.createObjectURL(new Blob(['import("' + location.origin + '/rt.js").then((rt) => { const a = performance.now(); rt.$sleep(0n, 50e6); postMessage(performance.now() - a >= 50); })'], { type: "text/javascript" })), { type: "module" });
log.push("worker sleep: " + await new Promise((r) => (wk.onmessage = (e) => r(e.data))));
await fetch("/result", { method: "POST", body: JSON.stringify(log) });
`;
const want = [
  "start: hello from Rust | note big | rgb(1, 2, 3)",
  "clicked twice: clicked 2 (click)",
  "input: TYPED",
  "canvas: [255, 0, 0, 255, 0, 0, 255, 255]",
  "later: timer fired | frame true | 200 SameOrigin: POST ping",
  "main-thread sleep: true can't sleep: a browser's main thread cannot block (sleep in a worker, or await a timer)",
  "worker sleep: true",
];
const got = await new Promise((resolve, reject) => {
  let chrome, err = "";
  const srv = http.createServer((q, r) => {
    const u = new URL(q.url, "http://x");
    // cross-origin isolated, so that SharedArrayBuffer (and with it a blocking sleep in a worker) exists
    r.setHeader("cross-origin-opener-policy", "same-origin"); r.setHeader("cross-origin-embedder-policy", "require-corp");
    if (u.pathname === "/rt.js") { r.setHeader("content-type", "text/javascript"); r.end(fs.readFileSync(path.join(root, "runtime/rt.js"))); return; }
    if (u.pathname === "/result") { let s = ""; q.on("data", (x) => (s += x)); q.on("end", () => { r.end(); chrome.kill(); srv.close(); clearTimeout(t); resolve(JSON.parse(s)); }); return; }
    if (u.pathname === "/") { r.setHeader("content-type", "text/html; charset=utf-8"); r.end(`<!doctype html><meta charset=utf-8><body><script type=module src=/app.js></script><script type=module>${test}</script>`); return; }
    if (u.pathname === "/app.js") { r.setHeader("content-type", "text/javascript"); r.end(bundle); return; }
    if (u.pathname === "/data") { let b = ""; q.on("data", (x) => (b += x)); q.on("end", () => setTimeout(() => r.end(q.method + " " + b), 30)); return; }
    r.statusCode = 404; r.end();
  });
  const t = setTimeout(() => { chrome?.kill(); srv.close(); reject(new Error("no result: " + (err.match(/CONSOLE[^\n]*|Uncaught[^\n]*/g) ?? []).slice(0, 6).join(" | "))); }, 25000);
  srv.listen(0, "127.0.0.1", () => {
    chrome = spawn("/Applications/Google Chrome.app/Contents/MacOS/Google Chrome", ["--headless=new", "--disable-gpu", "--no-first-run", "--enable-logging=stderr", "--user-data-dir=" + fs.mkdtempSync(path.join(os.tmpdir(), "websys-")), `http://127.0.0.1:${srv.address().port}/`]);
    chrome.stderr.on("data", (x) => (err += x));
  });
});
let bad = 0;
for (let i = 0; i < Math.max(want.length, got.length); i++) { const ok = want[i] === got[i]; bad += !ok; console.log(`${ok ? "ok  " : "FAIL"} ${got[i] ?? "(missing)"}${ok ? "" : `\n     want ${want[i]}`}`); }
process.exit(bad ? 1 : 0);
