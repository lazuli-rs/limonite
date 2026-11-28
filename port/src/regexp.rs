//! JS's `RegExp`.
//!
//! On the web it is JS's own. Natively it is `regress`, a regular expression engine written to ECMAScript's semantics
//! (not the `regex` crate's: backreferences, lookbehind, JS's `\d`, `\w`, `\s`, `.` and case folding), run on the
//! string's UTF-16 code units, so positions (`index`, `last_index`) are JS's too. `exec`, `test`, `replace` and
//! `split` follow the ECMAScript algorithms: `lastIndex` with the `g` and `y` flags, `$` patterns in a replacement,
//! an empty match moving on by one character, and a split's captured groups in its result.
//!
//! String methods that take a regex (`s.replace(re, ..)`, `s.split(re)`) are methods of [`RegExp`] here, as port has
//! no `String.prototype`. As in JS, a `RegExp` is a handle: a clone shares its `lastIndex`. An invalid pattern or
//! flags is a `SyntaxError` (`Thrown::error_name`).
use crate::Thrown;
type R<T> = Result<T, Thrown>;

/// JS's `RegExp`
#[derive(Clone)]
pub struct RegExp(imp::Re);

/// What `exec` found: `index` in UTF-16 code units, `groups[0]` the match, then each group (`None` for one that
/// took no part), and the named groups in pattern order
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegExpMatch {
    pub index: usize,
    pub groups: Vec<Option<String>>,
    pub named: Vec<(String, Option<String>)>,
}
impl RegExpMatch {
    /// the matched text (`m[0]`)
    pub fn as_str(&self) -> &str { self.groups[0].as_deref().unwrap_or("") }
    /// group `i` (`m[i]`)
    pub fn get(&self, i: usize) -> Option<&str> { self.groups.get(i).and_then(|g| g.as_deref()) }
    /// the named group (`m.groups.name`)
    pub fn name(&self, n: &str) -> Option<&str> { self.named.iter().find(|g| g.0 == n).and_then(|g| g.1.as_deref()) }
}

impl RegExp {
    /// `new RegExp(pattern, flags)`: a `SyntaxError` for an invalid pattern, or flags other than `dgimsuvy`, repeated,
    /// or `u` with `v`
    pub fn new(pattern: &str, flags: &str) -> R<RegExp> { imp::new(pattern, flags).map(RegExp) }
    /// `re.source`
    pub fn source(&self) -> String { imp::source(&self.0) }
    /// `re.flags`, in JS's order (`dgimsuvy`)
    pub fn flags(&self) -> String { imp::flags(&self.0) }
    pub fn global(&self) -> bool { self.flags().contains('g') }
    pub fn ignore_case(&self) -> bool { self.flags().contains('i') }
    pub fn multiline(&self) -> bool { self.flags().contains('m') }
    pub fn dot_all(&self) -> bool { self.flags().contains('s') }
    pub fn unicode(&self) -> bool { self.flags().contains('u') }
    pub fn unicode_sets(&self) -> bool { self.flags().contains('v') }
    pub fn sticky(&self) -> bool { self.flags().contains('y') }
    pub fn last_index(&self) -> usize { imp::last_index(&self.0) }
    pub fn set_last_index(&self, i: usize) { imp::set_last_index(&self.0, i) }
    /// `re.exec(s)`: with `g` or `y` from `last_index` (which moves to the match's end, or back to 0 when none),
    /// otherwise from the start
    pub fn exec(&self, s: &str) -> Option<RegExpMatch> { imp::exec(&self.0, s) }
    /// `re.test(s)`: whether `exec` finds a match (moving `last_index` as it does)
    pub fn test(&self, s: &str) -> bool { self.exec(s).is_some() }
    /// `s.replace(re, replacement)`: every match with `g`, else the first; `$&`, `` $` ``, `$'`, `$n`, `$<name>`, `$$`
    pub fn replace(&self, s: &str, replacement: &str) -> String { imp::replace(&self.0, s, replacement) }
    /// `s.replace(re, (m, ...) => ..)`: each match's replacement from `f`
    pub fn replace_with(&self, s: &str, mut f: impl FnMut(&RegExpMatch) -> String) -> String {
        let ms = self.matches_for_replace(s);
        let u: Vec<u16> = s.encode_utf16().collect();
        let mut out: Vec<u16> = vec![];
        let mut next = 0;
        for m in &ms {
            let r = f(m);
            let start = m.index.min(u.len());
            if start >= next {
                out.extend_from_slice(&u[next..start]);
                out.extend(r.encode_utf16());
                next = start + m.as_str().encode_utf16().count();
            }
        }
        if next < u.len() { out.extend_from_slice(&u[next..]) }
        String::from_utf16_lossy(&out)
    }
    /// `s.split(re, limit)`: the pieces between matches and, in between, each match's groups (`None` for one that
    /// took no part, as JS's `undefined`)
    pub fn split(&self, s: &str, limit: Option<u32>) -> Vec<Option<String>> { imp::split(&self.0, s, limit) }
    /// `[...s.matchAll(re)]` (`g` required, as JS's `matchAll`: a `TypeError` without it)
    pub fn match_all(&self, s: &str) -> R<Vec<RegExpMatch>> {
        if !self.global() { return Err(Thrown::new(crate::TypeError("String.prototype.matchAll called with a non-global RegExp argument".into()))) }
        // (on a copy, as matchAll does, so this regex's own lastIndex is left alone)
        let c = RegExp::new(&self.source(), &self.flags())?;
        c.set_last_index(self.last_index());
        Ok(c.matches_from_last_index(s))
    }
    /// the matches `replace` uses: all of them from 0 with `g`, else one `exec`
    fn matches_for_replace(&self, s: &str) -> Vec<RegExpMatch> {
        if !self.global() { return self.exec(s).into_iter().collect() }
        self.set_last_index(0);
        self.matches_from_last_index(s)
    }
    fn matches_from_last_index(&self, s: &str) -> Vec<RegExpMatch> {
        let mut ms = vec![];
        let unicode = self.unicode() || self.unicode_sets();
        while let Some(m) = self.exec(s) {
            // an empty match moves on by one character (a whole surrogate pair in unicode mode)
            if m.as_str().is_empty() { self.set_last_index(advance(s, self.last_index(), unicode)) }
            ms.push(m);
        }
        ms
    }
}
impl core::fmt::Debug for RegExp {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result { write!(f, "/{}/{}", self.source(), self.flags()) }
}
impl core::fmt::Display for RegExp {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result { write!(f, "/{}/{}", self.source(), self.flags()) }
}

/// ECMAScript's AdvanceStringIndex: the next position, past a surrogate pair in unicode mode
fn advance(s: &str, i: usize, unicode: bool) -> usize {
    if !unicode { return i + 1 }
    let u: Vec<u16> = s.encode_utf16().collect();
    if i + 1 < u.len() && (0xD800..0xDC00).contains(&u[i]) && (0xDC00..0xE000).contains(&u[i + 1]) { i + 2 } else { i + 1 }
}

// ---- natively: regress
#[cfg(not(limonite))]
mod imp {
    use super::{RegExpMatch, R};
    use crate::thrown::{SyntaxError, Thrown};
    use std::cell::Cell;
    use std::rc::Rc;

    pub struct Inner { re: regress::Regex, source: String, flags: String, global: bool, sticky: bool, unicode: bool, last: Cell<usize> }
    #[derive(Clone)]
    pub struct Re(Rc<Inner>);

    pub fn new(pattern: &str, flags: &str) -> R<Re> {
        let bad = |m: String| Thrown::new(SyntaxError(m));
        let mut f = regress::Flags::default();
        let mut seen = String::new();
        for c in flags.chars() {
            if !"dgimsuvy".contains(c) || seen.contains(c) { return Err(bad(format!("Invalid flags supplied to RegExp constructor '{flags}'"))) }
            seen.push(c);
            match c { 'i' => f.icase = true, 'm' => f.multiline = true, 's' => f.dot_all = true, 'u' => f.unicode = true, 'v' => f.unicode_sets = true, _ => {} }
        }
        if f.unicode && f.unicode_sets { return Err(bad(format!("Invalid flags supplied to RegExp constructor '{flags}'"))) }
        let re = regress::Regex::with_flags(pattern, f).map_err(|e| bad(format!("Invalid regular expression: /{pattern}/{flags}: {e}")))?;
        let flags: String = "dgimsuvy".chars().filter(|c| seen.contains(*c)).collect();
        Ok(Re(Rc::new(Inner { re, source: source_of(pattern), global: seen.contains('g'), sticky: seen.contains('y'), unicode: f.unicode || f.unicode_sets, flags, last: Cell::new(0) })))
    }
    /// ECMAScript's EscapeRegExpPattern: what `source` shows (`/` escaped, line terminators as escapes, `(?:)` for none)
    fn source_of(p: &str) -> String {
        if p.is_empty() { return "(?:)".into() }
        let mut o = String::new();
        let (mut esc, mut class) = (false, false);
        for c in p.chars() {
            match c {
                '/' if !esc && !class => o.push_str("\\/"),
                '\n' => o.push_str(if esc { "n" } else { "\\n" }),
                '\r' => o.push_str(if esc { "r" } else { "\\r" }),
                '\u{2028}' => o.push_str(if esc { "u2028" } else { "\\u2028" }),
                '\u{2029}' => o.push_str(if esc { "u2029" } else { "\\u2029" }),
                c => o.push(c),
            }
            if !esc { if c == '[' { class = true } else if c == ']' { class = false } }
            esc = !esc && c == '\\';
        }
        o
    }
    pub fn source(r: &Re) -> String { r.0.source.clone() }
    pub fn flags(r: &Re) -> String { r.0.flags.clone() }
    pub fn last_index(r: &Re) -> usize { r.0.last.get() }
    pub fn set_last_index(r: &Re, i: usize) { r.0.last.set(i) }

    fn to_match(u: &[u16], m: &regress::Match) -> RegExpMatch {
        let text = |rg: core::ops::Range<usize>| String::from_utf16_lossy(&u[rg]);
        let mut groups = vec![Some(text(m.range()))];
        groups.extend(m.captures.iter().map(|c| c.clone().map(text)));
        let named = m.named_groups().map(|(n, rg)| (n.to_string(), rg.map(text))).collect();
        RegExpMatch { index: m.range().start, groups, named }
    }
    /// ECMAScript's RegExpBuiltinExec
    pub fn exec(r: &Re, s: &str) -> Option<RegExpMatch> {
        let i = &r.0;
        let u: Vec<u16> = s.encode_utf16().collect();
        let from = if i.global || i.sticky { i.last.get() } else { 0 };
        let fail = || { if i.global || i.sticky { i.last.set(0) } None };
        if from > u.len() { return fail() }
        let found = if i.unicode { i.re.find_from_utf16(&u, from).next() } else { i.re.find_from_ucs2(&u, from).next() };
        let Some(m) = found else { return fail() };
        if i.sticky && m.range().start != from { return fail() }
        if i.global || i.sticky { i.last.set(m.range().end) }
        Some(to_match(&u, &m))
    }
    /// `s.replace(re, string)`: ECMAScript's RegExp.prototype[@@replace] with GetSubstitution
    pub fn replace(r: &Re, s: &str, rep: &str) -> String {
        let re = super::RegExp(r.clone());
        let u: Vec<u16> = s.encode_utf16().collect();
        // (`$<name>` means a group only when the pattern has named groups)
        re.replace_with(s, |m| substitute(&u, m, rep, !m.named.is_empty()))
    }
    /// ECMAScript's GetSubstitution
    fn substitute(u: &[u16], m: &RegExpMatch, rep: &str, named: bool) -> String {
        let r: Vec<char> = rep.chars().collect();
        let n = m.groups.len() - 1;
        let pos = m.index.min(u.len());
        let tail = (pos + m.as_str().encode_utf16().count()).min(u.len());
        let mut o = String::new();
        let mut k = 0;
        while k < r.len() {
            if r[k] != '$' || k + 1 >= r.len() { o.push(r[k]); k += 1; continue }
            let c = r[k + 1];
            let digit = |x: Option<&char>| x.and_then(|c| c.to_digit(10)).map(|d| d as usize);
            match c {
                '$' => { o.push('$'); k += 2 }
                '&' => { o.push_str(m.as_str()); k += 2 }
                '`' => { o.push_str(&String::from_utf16_lossy(&u[..pos])); k += 2 }
                '\'' => { o.push_str(&String::from_utf16_lossy(&u[tail..])); k += 2 }
                '0'..='9' => {
                    let d1 = digit(Some(&c)).unwrap();
                    match digit(r.get(k + 2)).map(|d2| d1 * 10 + d2) {
                        Some(nn) if (1..=n).contains(&nn) => { o.push_str(m.get(nn).unwrap_or("")); k += 3 }
                        _ if (1..=n).contains(&d1) => { o.push_str(m.get(d1).unwrap_or("")); k += 2 }
                        _ => { o.push('$'); k += 1 }
                    }
                }
                '<' if named => match r[k + 2..].iter().position(|&c| c == '>') {
                    Some(e) => { let name: String = r[k + 2..k + 2 + e].iter().collect(); o.push_str(m.name(&name).unwrap_or("")); k += 3 + e }
                    None => { o.push('$'); k += 1 }
                },
                _ => { o.push('$'); k += 1 }
            }
        }
        o
    }
    /// ECMAScript's RegExp.prototype[@@split]: at each position the regex matched there (sticky), an empty match at
    /// the last cut moving on by a character
    pub fn split(r: &Re, s: &str, limit: Option<u32>) -> Vec<Option<String>> {
        let i = &r.0;
        let lim = limit.map_or(u32::MAX as usize, |l| l as usize);
        let mut out: Vec<Option<String>> = vec![];
        if lim == 0 { return out }
        let u: Vec<u16> = s.encode_utf16().collect();
        let text = |a: usize, b: usize| Some(String::from_utf16_lossy(&u[a..b]));
        let find = |from: usize| if i.unicode { i.re.find_from_utf16(&u, from).next() } else { i.re.find_from_ucs2(&u, from).next() };
        if u.is_empty() { return if find(0).is_some_and(|m| m.range().start == 0) { out } else { vec![text(0, 0)] } }
        let (mut p, mut q) = (0, 0);
        while q < u.len() {
            // the first position at or after q where the regex matches is where a sticky match succeeds first
            let Some(m) = find(q) else { break };
            let (start, e) = (m.range().start, m.range().end.min(u.len()));
            if start >= u.len() { break }
            if e == p { q = super::advance(s, start, i.unicode); continue }
            out.push(text(p, start));
            if out.len() == lim { return out }
            p = e;
            for c in &m.captures {
                out.push(c.clone().map(|rg| String::from_utf16_lossy(&u[rg])));
                if out.len() == lim { return out }
            }
            q = p;
        }
        out.push(text(p, u.len()));
        out
    }
}

// ---- on the web: JS's own
#[cfg(limonite)]
mod imp {
    #![allow(improper_ctypes)]
    use super::{RegExpMatch, R};
    use crate::js::{text, thrown_from_js, threw, try2, Js};

    #[derive(Clone, Copy)]
    pub struct Re(Js);
    unsafe extern "C" {
        // (`globalThis.`: the module's own classes, this crate's `RegExp` among them, would shadow JS's)
        #[link_name = "js:const = (p, f) => new globalThis.RegExp(p, f)"] fn re_new() -> Js;
        #[link_name = "js:= $0($1, $2, $3)"] fn call2(t: Js, f: Js, a: Js, b: Js) -> Js;
        #[link_name = "js:= $0[\"@port/throw\"]"] fn thrown(r: Js) -> Js;
        #[link_name = "js:= $0.source"] fn source_(r: Js) -> String;
        #[link_name = "js:= $0.flags"] fn flags_(r: Js) -> String;
        #[link_name = "js:= $0.lastIndex"] fn last_(r: Js) -> usize;
        #[link_name = "js:= ($0.lastIndex = $1, undefined)"] fn set_last_(r: Js, i: usize);
        // [index, [m, g1, ...] with null for undefined, [[name, value or null], ...]] or null
        #[link_name = "js:= ((m) => m === null ? null : [m.index, Array.from(m, (x) => x === undefined ? null : x), m.groups ? Object.entries(m.groups).map(([k, v]) => [k, v === undefined ? null : v]) : []])($0.exec($1))"]
        fn exec_(r: Js, s: &str) -> Js;
        #[link_name = "js:= $0.replace($1, $2)"] fn replace_(s: &str, r: Js, rep: &str) -> String;
        #[link_name = "js:= $0.split($1, $2).map((x) => x === undefined ? null : x)"] fn split_(s: &str, r: Js, limit: Js) -> Js;
        #[link_name = "js:= $0 === null"] fn is_null(v: Js) -> bool;
        #[link_name = "js:= $0"] fn string_of(v: Js) -> String;
        #[link_name = "js:= $0"] fn num_of(v: Js) -> usize;
        #[link_name = "js:= $0.length"] fn len(a: Js) -> usize;
        #[link_name = "js:= $0[$1]"] fn at(a: Js, i: usize) -> Js;
        #[link_name = "js:= undefined"] fn undef() -> Js;
        #[link_name = "js:= $0"] fn num(n: f64) -> Js;
    }
    fn opt(v: Js) -> Option<String> { if unsafe { is_null(v) } { None } else { Some(unsafe { string_of(v) }) } }
    pub fn new(pattern: &str, flags: &str) -> R<Re> {
        let r = unsafe { call2(try2(), re_new(), text(pattern), text(flags)) };
        if unsafe { threw(r) } { Err(thrown_from_js(unsafe { thrown(r) })) } else { Ok(Re(r)) }
    }
    pub fn source(r: &Re) -> String { unsafe { source_(r.0) } }
    pub fn flags(r: &Re) -> String { unsafe { flags_(r.0) } }
    pub fn last_index(r: &Re) -> usize { unsafe { last_(r.0) } }
    pub fn set_last_index(r: &Re, i: usize) { unsafe { set_last_(r.0, i) } }
    pub fn exec(r: &Re, s: &str) -> Option<RegExpMatch> {
        let m = unsafe { exec_(r.0, s) };
        if unsafe { is_null(m) } { return None }
        let (g, n) = unsafe { (at(m, 1), at(m, 2)) };
        Some(RegExpMatch {
            index: unsafe { num_of(at(m, 0)) },
            groups: (0..unsafe { len(g) }).map(|i| opt(unsafe { at(g, i) })).collect(),
            named: (0..unsafe { len(n) }).map(|i| unsafe { (string_of(at(at(n, i), 0)), opt(at(at(n, i), 1))) }).collect(),
        })
    }
    pub fn replace(r: &Re, s: &str, rep: &str) -> String { unsafe { replace_(s, r.0, rep) } }
    pub fn split(r: &Re, s: &str, limit: Option<u32>) -> Vec<Option<String>> {
        let l = match limit { Some(l) => unsafe { num(l as f64) }, None => unsafe { undef() } };
        let a = unsafe { split_(s, r.0, l) };
        (0..unsafe { len(a) }).map(|i| opt(unsafe { at(a, i) })).collect()
    }
}
