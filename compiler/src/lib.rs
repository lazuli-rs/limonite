#![feature(rustc_private)]
#![allow(unused)]
extern crate rustc_abi;
extern crate rustc_ast;
extern crate rustc_attr_ir;
extern crate rustc_codegen_ssa;
extern crate rustc_const_eval;
extern crate rustc_data_structures;
extern crate rustc_driver;
extern crate rustc_errors;
extern crate rustc_hir;
extern crate rustc_index;
extern crate rustc_metadata;
extern crate rustc_middle;
extern crate rustc_session;
extern crate rustc_span;
extern crate rustc_structures;
extern crate rustc_target;

use rustc_codegen_ssa::traits::CodegenBackend;
use rustc_codegen_ssa::{CompiledModules, CrateInfo};
use rustc_metadata::EncodedMetadata;
use rustc_middle::dep_graph::WorkProductMap;
use rustc_middle::ty::TyCtxt;
use rustc_middle::util::Providers;
use rustc_session::config::OutputFilenames;
use rustc_session::{IncrCompSession, Session};
use std::any::Any;

pub mod cg;
pub mod consts;
pub mod exports;
pub mod imports;
pub mod inline;
pub mod intrinsics;
pub mod js;
pub mod module;
pub mod overlay;
pub mod pairs;
mod warn;
mod fields64;
pub mod rcfree;
pub mod refaddr;
pub mod rep;
pub mod shims;
pub mod split;
pub mod tree;


static DEFAULT_ATTRS: std::sync::OnceLock<for<'tcx> fn(TyCtxt<'tcx>, rustc_hir::def_id::LocalDefId) -> rustc_middle::middle::codegen_fn_attrs::CodegenFnAttrs> = std::sync::OnceLock::new();

const RUNTIME: &str = include_str!("../../runtime/rt.js");

/// the module and its TypeScript declarations (empty when nothing is exported)
static JS: std::sync::Mutex<Option<(String, String)>> = std::sync::Mutex::new(None);

pub struct JsBackend;

impl CodegenBackend for JsBackend {
    fn name(&self) -> &'static str { "js" }
    fn target_cpu(&self, _: &Session) -> String { String::new() }
    fn provide(&self, p: &mut Providers) {
        let _ = DEFAULT_ATTRS.set(p.queries.codegen_fn_attrs);
        p.queries.codegen_fn_attrs = |tcx, def| {
            let a = DEFAULT_ATTRS.get().unwrap()(tcx, def);
            if overlay::is_overlay(tcx, def.to_def_id()).is_some() || a.link_section.is_some_and(|s| s.as_str().starts_with("js:")) {
                let mut a = a.clone();
                a.inline = rustc_attr_ir::InlineAttr::Never;
                return a;
            }
            // keep the program's own functions as functions: the JS engine inlines, and the output stays readable
            use rustc_hir::def::DefKind;
            if tcx.crate_types().iter().any(|t| matches!(t, rustc_structures::CrateType::Executable | rustc_structures::CrateType::Cdylib))
                && matches!(tcx.def_kind(def), DefKind::Fn | DefKind::AssocFn)
                && matches!(a.inline, rustc_attr_ir::InlineAttr::None)
            {
                let mut a = a.clone();
                a.inline = rustc_attr_ir::InlineAttr::Never;
                return a;
            }
            a
        };
    }
    fn codegen_crate<'tcx>(&self, tcx: TyCtxt<'tcx>) -> Box<dyn Any> {
        // a program (main), or a library for JS (a cdylib, as for wasm-bindgen): its #[wasm_bindgen] exports. Test
        // binaries leave the exports out.
        // (every crate: its own calls that cannot work in JS, warned as it compiles)
        warn::scan_crate(tcx);
        let mut js: Option<(String, String)> = None;
        let main = tcx.entry_fn(()).map(|(d, _)| d);
        let lib = tcx.crate_types().contains(&rustc_structures::CrateType::Cdylib);
        if main.is_some() || lib {
            let exported = if tcx.sess.opts.test { vec![] } else { exports::find(tcx) };
            js = Some(rustc_middle::ty::print::with_no_trimmed_paths!(module::compile(tcx, main, &exported, RUNTIME)));
        }
        Box::new(js)
    }
    fn join_codegen(&self, ongoing: Box<dyn Any>, _s: &Session, _i: Option<&IncrCompSession>, outputs: &OutputFilenames, _c: &CrateInfo) -> (CompiledModules, WorkProductMap) {
        let js = ongoing.downcast::<Option<(String, String)>>().unwrap();
        if let Some((js, dts)) = *js {
            let p = outputs.with_extension("js");
            std::fs::write(&p, &js).unwrap();
            std::fs::write(p.with_file_name("rt.js"), RUNTIME).unwrap();
            *JS.lock().unwrap() = Some((js, dts));
        }
        (CompiledModules { modules: vec![], allocator_module: None }, WorkProductMap::default())
    }
    fn link(&self, sess: &Session, m: CompiledModules, info: CrateInfo, meta: EncodedMetadata, out: &OutputFilenames) {
        use rustc_structures::CrateType;
        // cargo expects the file that a wasm linker would have written (a program's or a cdylib's .wasm); it holds the JS
        let mut info = info;
        if let Some((js, dts)) = JS.lock().unwrap().take() {
            for t in [CrateType::Executable, CrateType::Cdylib] {
                if !info.crate_types.contains(&t) { continue }
                if let rustc_session::config::OutFileName::Real(p) = rustc_session::output::out_filename(sess, t, out, info.local_crate_name) {
                    // cargo copies only this file out of its build folder, so the declarations travel in it: limonite
                    // writes them to <name>.d.ts and removes the comment
                    let text = if dts.is_empty() { js.clone() } else { format!("{js}\n/* limonite:d.ts\n{dts}*/\n") };
                    std::fs::write(&p, text).unwrap();
                }
            }
        }
        info.crate_types.retain(|t| !matches!(t, CrateType::Executable | CrateType::Cdylib));
        if info.crate_types.is_empty() { return }
        rustc_codegen_ssa::back::link::link_binary(sess, &rustc_codegen_ssa::back::archive::ArArchiveBuilderBuilder, m, info, meta, out, self.name());
    }
}

#[unsafe(no_mangle)]
pub fn __rustc_codegen_backend() -> Box<dyn CodegenBackend> { Box::new(JsBackend) }
