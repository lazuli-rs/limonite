use dioxus::prelude::*;
#[component] fn Bad()->Element{ let v:Vec<u32>=vec![1]; let i=std::hint::black_box(9); let x=v[i]; rsx!{ p{"{x}"} } }
#[component] fn ErrC()->Element{ Err(anyhow_like())? ; rsx!{ p{"x"} } }
fn anyhow_like()->std::num::ParseIntError{ "z".parse::<i32>().unwrap_err() }
fn with_panic()->Element{ rsx!{ div{ p{"sibling"} ErrorBoundary{ handle_error: |_:ErrorContext| rsx!{ p{"FALLBACK"} }, Bad{} } } } }
fn with_err()->Element{ rsx!{ div{ p{"sibling"} ErrorBoundary{ handle_error: |_:ErrorContext| rsx!{ p{"FALLBACK"} }, ErrC{} } } } }
fn show(n:&str,f:fn()->Element){ let mut d=VirtualDom::new(f); d.rebuild_in_place(); let mut k=0; while k<3 { d.render_immediate(&mut dioxus::dioxus_core::NoOpMutations); k+=1 } println!("{n}: {}",dioxus_ssr::render(&d)); }
fn main(){ std::panic::set_hook(Box::new(|i|println!("  [panic hook] {}",i.to_string().lines().last().unwrap_or(""))));
 show("Result error in render",with_err); show("panic in render       ",with_panic); println!("still running"); }
