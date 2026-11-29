//! JS's `FormData`: JS's own on the web; natively the ordered list of name/value entries the standard defines.
//!
//! As in JS, a handle: a clone is the same FormData. Values are strings. An entry whose value is a file (a form's file
//! input, or a `Blob` appended by JS code) isn't supported yet: reading one stops with an error that says so.

/// JS's `FormData`
#[derive(Clone)]
pub struct FormData(imp::Data);

impl FormData {
    /// `new FormData()`: no entries
    pub fn new() -> FormData { FormData(imp::new()) }
    /// `new FormData(form, submitter)` (web only: natively there is no DOM): the form's entries, with the submitter's
    /// name and value among them where it has a name. A `TypeError` when `form` isn't a `<form>`, or the submitter isn't
    /// one of its submit buttons (a `NotFoundError` in some browsers).
    #[cfg(limonite)]
    pub fn from_form(form: crate::web::Js, submitter: Option<crate::web::Js>) -> Result<FormData, crate::Thrown> { imp::from_form(form, submitter).map(FormData) }
    /// `fd.append(name, value)`: a new entry, after the others
    pub fn append(&self, name: &str, value: &str) { imp::append(&self.0, name, value) }
    /// `fd.delete(name)`: every entry with that name
    pub fn delete(&self, name: &str) { imp::delete(&self.0, name) }
    /// `fd.get(name)`: the first entry's value, or `None`
    pub fn get(&self, name: &str) -> Option<String> { imp::get(&self.0, name) }
    /// `fd.getAll(name)`: every entry's value, in order
    pub fn get_all(&self, name: &str) -> Vec<String> { imp::get_all(&self.0, name) }
    /// `fd.has(name)`
    pub fn has(&self, name: &str) -> bool { imp::has(&self.0, name) }
    /// `fd.set(name, value)`: the first entry with that name gets the value and the others go; with none, a new one
    /// after the others
    pub fn set(&self, name: &str, value: &str) { imp::set(&self.0, name, value) }
    /// `[...fd.entries()]`: name and value of each entry, in order
    pub fn entries(&self) -> Vec<(String, String)> { imp::entries(&self.0) }
    /// `[...fd.keys()]`
    pub fn keys(&self) -> Vec<String> { self.entries().into_iter().map(|e| e.0).collect() }
    /// `[...fd.values()]`
    pub fn values(&self) -> Vec<String> { self.entries().into_iter().map(|e| e.1).collect() }
    /// The JS `FormData` itself, to hand to JS code (web only)
    #[cfg(limonite)]
    pub fn to_js(&self) -> crate::web::Js { imp::js(&self.0) }
}
impl Default for FormData { fn default() -> FormData { FormData::new() } }
impl core::fmt::Debug for FormData {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result { f.debug_tuple("FormData").field(&self.entries()).finish() }
}

/// (an entry read whose value is a file: not supported yet, and said so)
#[cfg_attr(not(limonite), allow(dead_code))]
fn file_entry(name: &str) -> ! { panic!("port::FormData: the entry {name:?} is a file, which port doesn't support yet (only string values)") }

// ---- natively: the entries themselves
#[cfg(not(limonite))]
mod imp {
    use std::cell::RefCell;
    use std::rc::Rc;
    pub type Data = Rc<RefCell<Vec<(String, String)>>>;
    pub fn new() -> Data { Rc::default() }
    pub fn append(d: &Data, k: &str, v: &str) { d.borrow_mut().push((k.into(), v.into())) }
    pub fn delete(d: &Data, k: &str) { d.borrow_mut().retain(|e| e.0 != k) }
    pub fn get(d: &Data, k: &str) -> Option<String> { d.borrow().iter().find(|e| e.0 == k).map(|e| e.1.clone()) }
    pub fn get_all(d: &Data, k: &str) -> Vec<String> { d.borrow().iter().filter(|e| e.0 == k).map(|e| e.1.clone()).collect() }
    pub fn has(d: &Data, k: &str) -> bool { d.borrow().iter().any(|e| e.0 == k) }
    pub fn set(d: &Data, k: &str, v: &str) {
        let mut d = d.borrow_mut();
        match d.iter().position(|e| e.0 == k) {
            Some(i) => { d[i].1 = v.into(); let mut j = 0; d.retain(|e| { j += 1; j - 1 <= i || e.0 != k }) }
            None => d.push((k.into(), v.into())),
        }
    }
    pub fn entries(d: &Data) -> Vec<(String, String)> { d.borrow().clone() }
}

// ---- on the web: JS's FormData
#[cfg(limonite)]
mod imp {
    #![allow(improper_ctypes)]
    use crate::js::{thrown_from_js, threw, try2, Js};
    #[derive(Clone, Copy)]
    pub struct Data(Js);
    unsafe extern "C" {
        // (`globalThis.`: this crate's own `FormData` class would shadow JS's)
        #[link_name = "js:= new globalThis.FormData()"] fn fd_new() -> Js;
        #[link_name = "js:const = (f, s) => new globalThis.FormData(f, s)"] fn fd_from() -> Js;
        #[link_name = "js:= $0($1, $2, $3)"] fn call2(t: Js, f: Js, a: Js, b: Js) -> Js;
        #[link_name = "js:= $0[\"@port/throw\"]"] fn thrown(r: Js) -> Js;
        #[link_name = "js:= undefined"] fn undef() -> Js;
        #[link_name = "js:= ($0.append($1, $2), undefined)"] fn fd_append(d: Js, k: &str, v: &str);
        #[link_name = "js:= ($0.delete($1), undefined)"] fn fd_delete(d: Js, k: &str);
        #[link_name = "js:= ($0.set($1, $2), undefined)"] fn fd_set(d: Js, k: &str, v: &str);
        #[link_name = "js:= $0.has($1)"] fn fd_has(d: Js, k: &str) -> bool;
        #[link_name = "js:= $0.get($1)"] fn fd_get(d: Js, k: &str) -> Js;
        #[link_name = "js:= $0.getAll($1)"] fn fd_get_all(d: Js, k: &str) -> Js;
        #[link_name = "js:= [...$0]"] fn fd_entries(d: Js) -> Js;
        #[link_name = "js:= $0 === null"] fn is_null(v: Js) -> bool;
        #[link_name = "js:= typeof $0 === \"string\""] fn is_string(v: Js) -> bool;
        #[link_name = "js:= $0"] fn string_of(v: Js) -> String;
        #[link_name = "js:= $0.length"] fn len(a: Js) -> usize;
        #[link_name = "js:= $0[$1]"] fn at(a: Js, i: usize) -> Js;
        #[link_name = "js:= $0[$1][0]"] fn key_at(a: Js, i: usize) -> String;
        #[link_name = "js:= $0[$1][1]"] fn value_at(a: Js, i: usize) -> Js;
    }
    pub fn new() -> Data { Data(unsafe { fd_new() }) }
    pub fn from_form(form: Js, submitter: Option<Js>) -> Result<Data, crate::Thrown> {
        let s = submitter.unwrap_or_else(|| unsafe { undef() });
        let r = unsafe { call2(try2(), fd_from(), form, s) };
        if unsafe { threw(r) } { Err(thrown_from_js(unsafe { thrown(r) })) } else { Ok(Data(r)) }
    }
    pub fn js(d: &Data) -> Js { d.0 }
    /// a value, which must be a string (not a File)
    fn value(name: &str, v: Js) -> String { if unsafe { is_string(v) } { unsafe { string_of(v) } } else { super::file_entry(name) } }
    pub fn append(d: &Data, k: &str, v: &str) { unsafe { fd_append(d.0, k, v) } }
    pub fn delete(d: &Data, k: &str) { unsafe { fd_delete(d.0, k) } }
    pub fn set(d: &Data, k: &str, v: &str) { unsafe { fd_set(d.0, k, v) } }
    pub fn has(d: &Data, k: &str) -> bool { unsafe { fd_has(d.0, k) } }
    pub fn get(d: &Data, k: &str) -> Option<String> { let v = unsafe { fd_get(d.0, k) }; if unsafe { is_null(v) } { None } else { Some(value(k, v)) } }
    pub fn get_all(d: &Data, k: &str) -> Vec<String> { let a = unsafe { fd_get_all(d.0, k) }; (0..unsafe { len(a) }).map(|i| value(k, unsafe { at(a, i) })).collect() }
    pub fn entries(d: &Data) -> Vec<(String, String)> {
        let a = unsafe { fd_entries(d.0) };
        (0..unsafe { len(a) }).map(|i| { let k = unsafe { key_at(a, i) }; let v = value(&k, unsafe { value_at(a, i) }); (k, v) }).collect()
    }
}
