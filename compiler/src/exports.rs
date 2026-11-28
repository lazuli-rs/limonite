//! JS exports: what the module offers to JS code that imports it.
//!
//! `#[wasm_bindgen]` on a function, struct or impl block (crates/wasm-bindgen/macro) writes one small Rust function per
//! exported thing, which takes and returns only `JsValue`s and does the conversions and argument checks itself. Its
//! `#[export_name]` is a descriptor, `js/1:export;<kind>;<class>;<name>;<params>;<ts params>;<ts result>`:
//!
//! | kind     | the function is                          | in JS                                  |
//! |----------|------------------------------------------|----------------------------------------|
//! | `fn`     | a free function                          | `export function name(params)`         |
//! | `class`  | a marker for an exported struct          | `export class Class`                   |
//! | `ctor`   | the constructor                          | `new Class(params)`                    |
//! | `method` | a method (its first argument is `this`)  | `obj.name(params)`                     |
//! | `static` | an associated function without `self`    | `Class.name(params)`                   |
//! | `getter` | a getter (`this` only)                   | `obj.name`                             |
//! | `setter` | a setter (`this`, the value)             | `obj.name = v`                         |
//! | `start`  | `#[wasm_bindgen(start)]`                 | runs when the module loads             |
//! | `const`  | `#[wasm_bindgen(constant)]` (ours)       | `export const name = <its result>`, computed when the module loads |
//! | `dispose`| drops the value                          | `obj[Symbol.dispose]()`, only if dropping it does something a program can see |
//! | `enum`   | a marker for a number enum (`A=0,B=5`)   | `export const E = { A: 0, B: 5, 0: "A", 5: "B" }` |
//!
//! Only the crate being built exports, plus what its root re-exports from dependencies (`pub use dep::{f, S}`, or
//! `pub use dep::*`). Every call from JS goes
//! through the runtime's `$call`, which refuses to run once Rust has panicked (the module is poisoned).
//! An exported struct is a JS class whose objects hold the Rust value under a private symbol: JS sees methods,
//! getters and setters, never the representation's fields.
use rustc_hir::def::DefKind;
use rustc_hir::def_id::DefId;
use rustc_middle::ty::TyCtxt;

#[derive(Clone, Debug)]
pub struct Export {
    pub def: DefId,
    pub kind: String,
    pub class: String,
    pub name: String,
    pub params: Vec<String>,
    pub ts_params: Vec<String>,
    pub ts_ret: String,
}

const PREFIX: &str = "js/1:export;";

fn descriptor(tcx: TyCtxt<'_>, def: DefId) -> Option<Export> {
    let name = tcx.codegen_fn_attrs(def).symbol_name?;
    let d = name.as_str().strip_prefix(PREFIX)?;
    let p: Vec<&str> = d.split(';').collect();
    if p.len() != 6 { tcx.dcx().span_err(tcx.def_span(def), format!("limonite: a malformed export descriptor `{}` (from a different wasm-bindgen macro?)", name)); return None }
    let list = |s: &str| if s.is_empty() { vec![] } else { s.split(',').map(|x| x.to_string()).collect() };
    Some(Export { def, kind: p[0].into(), class: p[1].into(), name: p[2].into(), params: list(p[3]), ts_params: list(p[4]), ts_ret: p[5].into() })
}

/// The exports of the crate being built, in source order, then those it re-exports.
pub fn find(tcx: TyCtxt<'_>) -> Vec<Export> {
    let mut out = vec![];
    for def in tcx.hir_crate_items(()).definitions() {
        let def = def.to_def_id();
        if !matches!(tcx.def_kind(def), DefKind::Fn | DefKind::AssocFn) { continue }
        out.extend(descriptor(tcx, def));
    }
    out.sort_by_key(|e| tcx.def_span(e.def).lo().0);
    // a dependency's export, re-exported by the crate root: the functions the macro wrote next to the item (named
    // `__limonite_export_<item>`, and for a struct also `__limonite_export_<item>_<member>`)
    for child in tcx.module_children_local(rustc_hir::def_id::CRATE_DEF_ID) {
        if !child.vis.is_public() { continue }
        let Some(d) = child.res.opt_def_id() else { continue };
        if d.is_local() || !matches!(tcx.def_kind(d), DefKind::Fn | DefKind::Struct | DefKind::Enum) { continue }
        let item = tcx.item_name(d);
        let (whole, member) = (format!("__limonite_export_{item}"), format!("__limonite_export_{item}_"));
        let is_struct = tcx.def_kind(d) == DefKind::Struct;
        for c in tcx.module_children(tcx.parent(d)) {
            let n = c.ident.name.as_str();
            if n != whole && !(is_struct && n.starts_with(&member)) { continue }
            let Some(f) = c.res.opt_def_id() else { continue };
            if matches!(tcx.def_kind(f), DefKind::Fn) && !out.iter().any(|e| e.def == f) { out.extend(descriptor(tcx, f)) }
        }
    }
    out
}

/// Types TypeScript knows by these names
const TS_GLOBALS: &[&str] = &["Function", "Object", "Array", "Promise", "Date", "Map", "Set", "Error", "RegExp", "Uint8Array", "Int8Array", "Uint16Array", "Int16Array", "Uint32Array", "Int32Array", "Float32Array", "Float64Array", "BigInt64Array", "BigUint64Array", "Uint8ClampedArray", "ArrayBuffer", "DataView", "Symbol"];

/// The module's export code and its TypeScript declarations, given the JS name of each export's Rust function
/// (`fun`) and a way to make fresh module-level names.
pub fn text(exports: &[Export], fun: &dyn Fn(DefId) -> String, fresh: &mut dyn FnMut(&str) -> String) -> (String, String) {
    let mut js = String::new();
    let mut dts = String::new();
    let mut names: Vec<(String, String)> = vec![];
    let classes: Vec<String> = {
        let mut c: Vec<String> = vec![];
        for e in exports { if !e.class.is_empty() && !c.contains(&e.class) { c.push(e.class.clone()) } }
        c
    };
    let enums: Vec<&Export> = exports.iter().filter(|e| e.kind == "enum").collect();
    // `@Name` in a TypeScript type: the exported class of that name, a TypeScript global, or `any`
    let ts = |t: &str| -> String {
        let mut o = String::new();
        let mut rest = t;
        while let Some(i) = rest.find('@') {
            o += &rest[..i];
            let r = &rest[i + 1..];
            let end = r.find(|c: char| !(c.is_alphanumeric() || c == '_')).unwrap_or(r.len());
            let n = &r[..end];
            o += if classes.iter().any(|c| c == n) || enums.iter().any(|e| e.name == n) || TS_GLOBALS.contains(&n) { n } else { "any" };
            rest = &r[end..];
        }
        o + rest
    };
    let sig = |e: &Export| -> String { e.params.iter().zip(e.ts_params.iter().map(|t| ts(t)).chain(std::iter::repeat("any".into()))).map(|(p, t)| format!("{p}: {t}")).collect::<Vec<_>>().join(", ") };
    let args = |e: &Export| e.params.join(", ");
    let with = |first: &str, e: &Export| -> String { std::iter::once(first.to_string()).chain(e.params.iter().cloned()).collect::<Vec<_>>().join(", ") };
    for c in &classes {
        let local = fresh(c);
        let mut body = String::new();
        let mut decl = String::new();
        match exports.iter().find(|e| e.kind == "ctor" && &e.class == c) {
            Some(e) => {
                body += &format!("  constructor({}) {{\n    return $call({});\n  }}\n", args(e), with(&fun(e.def), e));
                decl += &format!("  constructor({});\n", sig(e));
            }
            None => {
                body += &format!("  constructor() {{\n    throw new TypeError(\"{c} has no constructor: Rust code makes them (#[wasm_bindgen(constructor)] adds one)\");\n  }}\n");
                decl += "  private constructor();\n";
            }
        }
        for e in exports.iter().filter(|e| &e.class == c && !matches!(e.kind.as_str(), "class" | "ctor")) {
            let f = fun(e.def);
            match e.kind.as_str() {
                "method" => { body += &format!("  {}({}) {{\n    return $call({});\n  }}\n", e.name, args(e), with(&format!("{f}, this"), e)); decl += &format!("  {}({}): {};\n", e.name, sig(e), ts(&e.ts_ret)); }
                "static" => { body += &format!("  static {}({}) {{\n    return $call({});\n  }}\n", e.name, args(e), with(&f, e)); decl += &format!("  static {}({}): {};\n", e.name, sig(e), ts(&e.ts_ret)); }
                "getter" => { body += &format!("  get {}() {{\n    return $call({f}, this);\n  }}\n", e.name); }
                "setter" => { body += &format!("  set {}({}) {{\n    $call({});\n  }}\n", e.name, args(e), with(&format!("{f}, this"), e)); }
                "dispose" => { body += &format!("  [Symbol.dispose]() {{\n    $call({f}, this);\n  }}\n"); decl += "  [Symbol.dispose](): void;\n"; }
                _ => {}
            }
        }
        // a property: its getter's type; read-only without a setter
        for g in exports.iter().filter(|e| &e.class == c && e.kind == "getter") {
            let ro = if exports.iter().any(|s| s.kind == "setter" && &s.class == c && s.name == g.name) { "" } else { "readonly " };
            decl += &format!("  {ro}{}: {};\n", g.name, ts(&g.ts_ret));
        }
        // the class's own name is the exported one (JS shows it: `#<Point>`, `constructor.name`), whatever local name
        // it needed to avoid the Rust struct's class
        let head = if &local == c { format!("class {c}") } else { format!("const {local} = class {c}") };
        js += &format!("\n{head} {{\n{body}}};\n$register({}, {local});\n", crate::tree::escape(c));
        dts += &format!("export class {c} {{\n{decl}}}\n");
        names.push((local, c.clone()));
    }
    for e in &enums {
        let local = fresh(&e.name);
        let vs: Vec<(&str, &str)> = e.params.iter().filter_map(|p| p.split_once('=')).collect();
        let fields: Vec<String> = vs.iter().map(|(n, v)| format!("{n}: {v}")).chain(vs.iter().map(|(n, v)| format!("{v}: \"{n}\""))).collect();
        js += &format!("\nconst {local} = Object.freeze({{ {} }});\n", fields.join(", "));
        dts += &format!("export enum {} {{\n{}}}\n", e.name, vs.iter().map(|(n, v)| format!("  {n} = {v},\n")).collect::<String>());
        names.push((local, e.name.clone()));
    }
    for e in exports.iter().filter(|e| e.kind == "const") {
        let local = fresh(&e.name);
        js += &format!("\nconst {local} = $call({});\n", fun(e.def));
        dts += &format!("export const {}: {};\n", e.name, ts(&e.ts_ret));
        names.push((local, e.name.clone()));
    }
    for e in exports.iter().filter(|e| e.kind == "fn") {
        let local = fresh(&e.name);
        js += &format!("\nfunction {local}({}) {{\n  return $call({});\n}}\n", args(e), with(&fun(e.def), e));
        dts += &format!("export function {}({}): {};\n", e.name, sig(e), ts(&e.ts_ret));
        names.push((local, e.name.clone()));
    }
    if !names.is_empty() {
        js += &format!("\nexport {{ {} }};\n", names.iter().map(|(l, n)| if l == n { n.clone() } else { format!("{l} as {n}") }).collect::<Vec<_>>().join(", "));
    }
    for e in exports.iter().filter(|e| e.kind == "start") { js += &format!("\n$call({});\n", fun(e.def)); }
    (js, dts)
}
