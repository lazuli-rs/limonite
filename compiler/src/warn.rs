//! Build-time warnings for the program's own code (not std's, nor a dependency's from the registry or git): calls of
//! std's functions that cannot work in the JS output, found in each crate's type-checked bodies as it compiles (before
//! MIR: optimized, such a call often disappears, its result known), and, from the passes (module.rs), code the backend
//! cannot compile yet. `LIMONITE_WARN=0`: none.
use rustc_hir::intravisit::{self, Visitor};
use rustc_middle::ty::{self, TyCtxt};

/// What a call to std's `path` cannot do in the JS output, if it is one of those: the platform has no threads, no
/// processes, no sockets, and (so far) no file system, and a panic ends the program
pub fn cannot_work(path: &str) -> Option<&'static str> {
    Some(match path {
        p if p.starts_with("std::thread::") && (p.ends_with("::spawn") || p.ends_with("::spawn_scoped") || p.ends_with("::scope")) => "threads can't run in JS: spawning one returns an Unsupported error (and `spawn`'s unwrap panics)",
        "std::panic::catch_unwind" => "catch_unwind can't catch here: the JS output has no unwinding, so a panic ends the program",
        p if p.starts_with("std::process::Command::") && (p.ends_with("::spawn") || p.ends_with("::output") || p.ends_with("::status")) => "processes can't be started from JS: this returns an Unsupported error",
        p if p.starts_with("std::net::") && (p.ends_with("::connect") || p.ends_with("::bind") || p.ends_with("::connect_timeout")) => "sockets aren't available in JS: this returns an Unsupported error (port::fetch is HTTP)",
        p if p.starts_with("std::fs::") && !p.contains("::inner") && !p.starts_with("std::fs::Permissions") => "the file system isn't available in the JS output: this returns an Unsupported error",
        "std::env::current_dir" | "std::env::set_current_dir" => "there is no working directory in the JS output: this returns an Unsupported error",
        _ => return None,
    })
}

/// A span in the program's own code: not std's sources, nor a dependency's from the registry or git; a macro
/// expansion's call site
pub fn user_span(tcx: TyCtxt<'_>, span: rustc_span::Span) -> Option<rustc_span::Span> {
    let span = span.source_callsite();
    if span.is_dummy() { return None }
    let f = tcx.sess.source_map().lookup_source_file(span.lo());
    let rustc_span::FileName::Real(r) = &f.name else { return None };
    let p = r.local_path()?.to_string_lossy();
    if p.contains("/.cargo/registry/") || p.contains("/.cargo/git/") || p.contains("/library/") && (p.contains("/rust-src/") || p.contains("/rustlib/")) { return None }
    Some(span)
}

pub fn enabled() -> bool { !std::env::var("LIMONITE_WARN").is_ok_and(|v| v == "0") }

/// This crate's calls of std's functions that cannot work in the JS output, each warned at its call
pub fn scan_crate(tcx: TyCtxt<'_>) {
    if !enabled() { return }
    struct V<'tcx> { tcx: TyCtxt<'tcx>, tr: &'tcx ty::TypeckResults<'tcx> }
    impl<'tcx> Visitor<'tcx> for V<'tcx> {
        fn visit_expr(&mut self, e: &'tcx rustc_hir::Expr<'tcx>) {
            let callee = match e.kind {
                rustc_hir::ExprKind::Call(f, _) => match self.tr.expr_ty_adjusted(f).kind() { ty::FnDef(d, _) => Some(*d), _ => None },
                rustc_hir::ExprKind::MethodCall(..) => self.tr.type_dependent_def_id(e.hir_id),
                _ => None,
            };
            if let Some(d) = callee {
                if let Some(w) = cannot_work(&crate::overlay::path(self.tcx, d)) {
                    if let Some(s) = user_span(self.tcx, e.span) { self.tcx.dcx().span_warn(s, format!("limonite: {w}")); }
                }
            }
            intravisit::walk_expr(self, e)
        }
    }
    for def in tcx.hir_body_owners() {
        if user_span(tcx, tcx.def_span(def)).is_none() { continue }
        let tr = tcx.typeck(def);
        let body = tcx.hir_body_owned_by(def);
        V { tcx, tr }.visit_body(body);
    }
}
