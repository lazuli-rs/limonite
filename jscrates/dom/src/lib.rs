//! Common DOM APIs through web-sys, printed as it goes: the same crate built by Limonite and by wasm-bindgen must
//! print the same in the same DOM (jsdom).
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{console, Document, Element, HtmlElement, HtmlInputElement};

fn log(s: &str) { console::log_1(&JsValue::from_str(s)); }

#[wasm_bindgen(start)]
pub fn run() -> Result<(), JsValue> {
    let window = web_sys::window().ok_or("no window")?;
    let doc: Document = window.document().ok_or("no document")?;
    let body = doc.body().ok_or("no body")?;
    // elements, attributes, classes, styles, text
    let div = doc.create_element("div")?;
    div.set_id("box");
    div.set_attribute("data-kind", "card")?;
    div.class_list().add_2("a", "b")?;
    div.class_list().toggle("b")?;
    let hd: HtmlElement = div.clone().dyn_into()?;
    hd.style().set_property("color", "red")?;
    hd.set_inner_text("ignored by jsdom maybe");
    div.set_text_content(Some("héllo 😀"));
    body.append_child(&div)?;
    log(&format!("div: {} id={} kind={:?} class={:?} color={:?}", div.tag_name(), div.id(), div.get_attribute("data-kind"), div.class_name(), hd.style().get_property_value("color")?));
    log(&format!("text {:?} len {}", div.text_content(), div.text_content().unwrap_or_default().chars().count()));
    // tree: children, queries, fragments, comments
    for i in 0..3 { let li = doc.create_element("li")?; li.set_text_content(Some(&format!("item {i}"))); li.set_class_name(if i % 2 == 0 { "even" } else { "odd" }); div.append_child(&li)?; }
    let evens = doc.query_selector_all("#box li.even")?;
    log(&format!("query: {} evens, first {:?}", evens.length(), evens.item(0).and_then(|n| n.text_content())));
    let frag = doc.create_document_fragment();
    frag.append_child(&doc.create_comment("c"))?;
    frag.append_child(&doc.create_text_node("t"))?;
    div.append_child(&frag)?;
    log(&format!("children {} nodes {} html {}", div.children().length(), div.child_nodes().length(), div.inner_html().len()));
    let attrs = div.attributes();
    log(&format!("attrs {}: {:?}", attrs.length(), (0..attrs.length()).filter_map(|i| attrs.item(i)).map(|a| a.name()).collect::<Vec<_>>()));
    // dyn_into across types, instanceof
    let n: web_sys::Node = div.clone().into();
    log(&format!("node is element {} is input {}", n.dyn_ref::<Element>().is_some(), n.dyn_ref::<HtmlInputElement>().is_some()));
    // events through closures
    let count = Rc::new(RefCell::new(0));
    let c2 = count.clone();
    let on_click = Closure::<dyn FnMut(web_sys::MouseEvent)>::new(move |e: web_sys::MouseEvent| { *c2.borrow_mut() += 1; log(&format!("click at {} {} button {}", e.client_x(), e.client_y(), e.button())); });
    div.add_event_listener_with_callback("click", on_click.as_ref().unchecked_ref())?;
    let init = web_sys::MouseEventInit::new(); init.set_client_x(3); init.set_client_y(4); init.set_bubbles(true);
    let e1 = web_sys::MouseEvent::new_with_mouse_event_init_dict("click", &init)?;
    div.dispatch_event(&e1)?;
    let e2 = web_sys::MouseEvent::new("click")?;
    div.dispatch_event(&e2)?;
    log(&format!("clicks {}", count.borrow()));
    on_click.forget();
    // keyboard, custom events, input values
    let input: HtmlInputElement = doc.create_element("input")?.dyn_into()?;
    input.set_value("abc");
    body.append_child(&input)?;
    let on_key = Closure::<dyn FnMut(web_sys::KeyboardEvent)>::new(|e: web_sys::KeyboardEvent| log(&format!("key {:?} shift {}", e.key(), e.shift_key())));
    input.add_event_listener_with_callback("keydown", on_key.as_ref().unchecked_ref())?;
    let ki = web_sys::KeyboardEventInit::new(); ki.set_key("Enter"); ki.set_shift_key(true);
    let k1 = web_sys::KeyboardEvent::new_with_keyboard_event_init_dict("keydown", &ki)?;
    input.dispatch_event(&k1)?;
    on_key.forget();
    log(&format!("input value {:?}", input.value()));
    let ci = web_sys::CustomEventInit::new(); ci.set_detail(&JsValue::from_f64(42.0));
    let on_custom = Closure::<dyn FnMut(web_sys::CustomEvent)>::new(|e: web_sys::CustomEvent| log(&format!("custom detail {:?}", e.detail().as_f64())));
    body.add_event_listener_with_callback("ping", on_custom.as_ref().unchecked_ref())?;
    let c1 = web_sys::CustomEvent::new_with_event_init_dict("ping", &ci)?;
    body.dispatch_event(&c1)?;
    on_custom.forget();
    // storage, URLs, parsing
    let st = window.local_storage()?.ok_or("no storage")?;
    st.set_item("k", "v1")?;
    log(&format!("storage {:?} {:?} len {}", st.get_item("k")?, st.get_item("missing")?, st.length()?));
    let url = web_sys::Url::new("https://example.com/a/b?x=1&y=two#frag")?;
    url.search_params().append("z", "3 4");
    log(&format!("url {} host {} path {} q {:?}", url.href(), url.host(), url.pathname(), url.search_params().get("y")));
    let parsed = web_sys::DomParser::new()?.parse_from_string("<p class=q>hi <b>there</b></p>", web_sys::SupportedType::TextHtml)?;
    log(&format!("parsed {:?}", parsed.query_selector("p.q b")?.and_then(|b| b.text_content())));
    // removal
    div.remove();
    log(&format!("box after remove {}", doc.get_element_by_id("box").is_some()));
    Ok(())
}
