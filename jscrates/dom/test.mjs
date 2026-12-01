// Runs the DOM program (src/lib.rs's start function) in a jsdom document: the JS build (target/js/dom.js), or the
// module given, the wasm-bindgen build that expected.out comes from (oracle.sh). jsdom is this folder's own
// dependency (package.json, pinned in package-lock.json), installed on first use.
import { spawnSync } from "node:child_process";
import { existsSync } from "node:fs";
import { createRequire } from "node:module";
const here = new URL(".", import.meta.url).pathname;
if (!existsSync(here + "node_modules/jsdom")) {
  const r = spawnSync("npm", ["ci", "--no-audit", "--no-fund", "--silent"], { cwd: here, stdio: "inherit" });
  if (r.status !== 0) { console.error("jscrates/dom: `npm ci` failed: jsdom is needed to run this test"); process.exit(1); }
}
const { JSDOM } = createRequire(here + "package.json")("jsdom");
const dom = new JSDOM("<!doctype html><html><body></body></html>", { url: "https://example.org/" });
for (const k of ["window", "document", "location", "localStorage", "Node", "Element", "HTMLElement", "HTMLInputElement", "HTMLButtonElement", "HTMLTemplateElement", "Event", "MouseEvent", "KeyboardEvent", "CustomEvent", "DocumentFragment", "Text", "Comment", "Attr", "NamedNodeMap", "NodeList", "HTMLCollection", "DOMTokenList", "CSSStyleDeclaration", "DOMParser", "Storage", "Location", "Document", "EventTarget"]) globalThis[k] = dom.window[k];
globalThis.self = globalThis;
// web_sys::window() asks whether the global object is a Window: here it stands in for jsdom's
globalThis.Window = class { static [Symbol.hasInstance](x) { return x === globalThis || x instanceof dom.window.Window; } };
await import(process.argv[2] ?? "./target/js/dom.js");
