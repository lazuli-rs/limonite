// web-sys in a browser (web/websys.mjs runs it in headless Chrome): building the DOM, classes and styles, event
// listeners, a timer and an animation frame from Rust closures, fetch with a RequestInit (a dictionary and a string
// enum) awaited as a Rust future, and canvas pixels through Clamped bytes.
use std::cell::Cell;
use std::rc::Rc;
use wasm_bindgen::prelude::*;
use wasm_bindgen::Clamped;
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{CanvasRenderingContext2d, Element, HtmlCanvasElement, HtmlElement, HtmlInputElement, ImageData, Request, RequestInit, RequestMode, Response};

fn line(document: &web_sys::Document, id: &str) -> Element {
    let e = document.create_element("pre").unwrap();
    e.set_id(id);
    document.body().unwrap().append_child(&e).unwrap();
    e
}

fn main() {
    let window = web_sys::window().expect("a window");
    let document = window.document().expect("a document");
    let body = document.body().expect("a body");
    let p: Element = document.create_element("p").unwrap();
    p.set_id("msg");
    p.set_text_content(Some("hello from Rust"));
    p.class_list().add_2("note", "big").unwrap();
    let ph: HtmlElement = p.clone().dyn_into().unwrap();
    ph.style().set_property("color", "rgb(1, 2, 3)").unwrap();
    body.append_child(&p).unwrap();

    let button: HtmlElement = document.create_element("button").unwrap().dyn_into().unwrap();
    button.set_text_content(Some("count"));
    let count = Rc::new(Cell::new(0));
    let shown = p.clone();
    let on_click = Closure::<dyn FnMut(web_sys::Event)>::new(move |e: web_sys::Event| {
        count.set(count.get() + 1);
        shown.set_text_content(Some(&format!("clicked {} ({})", count.get(), e.type_())));
    });
    button.add_event_listener_with_callback("click", on_click.as_ref().unchecked_ref()).unwrap();
    on_click.forget();
    body.append_child(&button).unwrap();

    let input: HtmlInputElement = document.create_element("input").unwrap().dyn_into().unwrap();
    let echo = line(&document, "echo");
    let inp = input.clone();
    let on_input = Closure::<dyn FnMut()>::new(move || echo.set_text_content(Some(&inp.value().to_uppercase())));
    input.set_oninput(Some(on_input.as_ref().unchecked_ref()));
    on_input.forget();
    body.append_child(&input).unwrap();

    let timer = line(&document, "timer");
    let t = timer.clone();
    window.set_timeout_with_callback_and_timeout_and_arguments_0(Closure::once_into_js(move || t.set_text_content(Some("timer fired"))).unchecked_ref(), 20).unwrap();
    let frame = line(&document, "frame");
    let f = frame.clone();
    window.request_animation_frame(Closure::<dyn FnMut(f64)>::new(move |ts: f64| f.set_text_content(Some(&format!("frame {}", ts > 0.0)))).into_js_value().unchecked_ref()).unwrap();

    let canvas: HtmlCanvasElement = document.create_element("canvas").unwrap().dyn_into().unwrap();
    canvas.set_width(2);
    canvas.set_height(1);
    let cx: CanvasRenderingContext2d = canvas.get_context("2d").unwrap().unwrap().dyn_into().unwrap();
    let pixels = [255u8, 0, 0, 255, 0, 0, 255, 255];
    let img = ImageData::new_with_u8_clamped_array_and_sh(Clamped(&pixels), 2, 1).unwrap();
    cx.put_image_data(&img, 0.0, 0.0).unwrap();
    let back = cx.get_image_data(0.0, 0.0, 2.0, 1.0).unwrap().data();
    line(&document, "canvas").set_text_content(Some(&format!("{:?}", back.0)));

    let out = line(&document, "data");
    spawn_local(async move {
        let opts = RequestInit::new();
        opts.set_method("POST");
        opts.set_mode(RequestMode::SameOrigin);
        opts.set_body(&JsValue::from_str("ping"));
        let req = Request::new_with_str_and_init("/data", &opts).unwrap();
        let mode = req.mode();
        let resp: Response = JsFuture::from(window.fetch_with_request(&req)).await.unwrap().dyn_into().unwrap();
        let text = JsFuture::from(resp.text().unwrap()).await.unwrap();
        out.set_text_content(Some(&format!("{} {:?}: {}", resp.status(), mode, text.as_string().unwrap())));
    });
}
