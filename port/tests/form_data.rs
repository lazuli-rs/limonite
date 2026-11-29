//! FormData, against what Node gives for the same JS. Runs natively (`cargo test`) and compiled to JS (`limonite
//! test`), with the same expectations. (`FormData::from_form` needs a DOM: not run here.)
use port::FormData;

// const fd = new FormData(); fd.append("a", "1"); fd.append("b", "2"); fd.append("a", "3");
// [fd.get("a"), fd.getAll("a"), fd.has("b"), fd.has("c"), fd.get("c")]   →  "1", ["1","3"], true, false, null
#[test]
fn append_get() {
    let fd = FormData::new();
    fd.append("a", "1");
    fd.append("b", "2");
    fd.append("a", "3");
    assert_eq!(fd.get("a").as_deref(), Some("1"));
    assert_eq!(fd.get_all("a"), ["1", "3"]);
    assert!(fd.has("b") && !fd.has("c"));
    assert_eq!(fd.get("c"), None);
    assert_eq!(fd.get_all("c"), Vec::<String>::new());
}

// fd: a=1 b=2 a=3 c=4; fd.set("a", "x")   →  a=x b=2 c=4 (the first replaced in place, the rest gone);
// fd.set("d", "5")   →  appended; fd.delete("b")   →  every b gone
#[test]
fn set_delete_entries() {
    let fd = FormData::new();
    for (k, v) in [("a", "1"), ("b", "2"), ("a", "3"), ("c", "4")] { fd.append(k, v) }
    fd.set("a", "x");
    assert_eq!(fd.entries(), [("a".to_string(), "x".to_string()), ("b".into(), "2".into()), ("c".into(), "4".into())]);
    fd.set("d", "5");
    fd.append("b", "6");
    fd.delete("b");
    assert_eq!(fd.keys(), ["a", "c", "d"]);
    assert_eq!(fd.values(), ["x", "4", "5"]);
}

// a handle: a clone is the same FormData; names and values are any text
#[test]
fn handle_and_text() {
    let fd = FormData::new();
    let same = fd.clone();
    same.append("ключ", "значение & = ?");
    same.append("", "");
    assert_eq!(fd.get("ключ").as_deref(), Some("значение & = ?"));
    assert_eq!(fd.get("").as_deref(), Some(""));
    assert_eq!(format!("{fd:?}"), r#"FormData([("ключ", "значение & = ?"), ("", "")])"#);
}
