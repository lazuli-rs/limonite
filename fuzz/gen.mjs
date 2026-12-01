// node fuzz/gen.mjs <seed>: a random Rust program, well defined (no panic, no UB: divisions by `(y | 1)`, shift
// amounts masked, indices modulo a length that is never 0, loops bounded), that prints what it computes. The same seed
// gives the same program. Used by fuzz/run.mjs (docs/FUZZ.md).
//
// Typed bottom-up: a scope of variables with their types; an expression of a wanted type is a literal, a variable, or
// an operation over smaller expressions, chosen at random and depth-limited.

// ---- random numbers (mulberry32: small, seedable, the same everywhere)
export function generate(seed) {
  let st = seed >>> 0;
  const rnd = () => { st = (st + 0x6d2b79f5) >>> 0; let t = st; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
  const int = (n) => Math.floor(rnd() * n);
  const pick = (a) => a[int(a.length)];
  const chance = (p) => rnd() < p;
  // (the eighth set: three programs in ten built with overflow checks, using plain arithmetic, which then panics on
  // overflow with Rust's message; most operations with a small operand, so that a program goes on a while)
  const ovf = chance(0.3);

  // ---- types: {k: "int", t: "u8"..}, {k: "bool"}, {k: "f64"}, {k: "tuple", a, b}, {k: "arr", e, n}, {k: "vec", e},
  // {k: "opt", e}, {k: "struct", i}, {k: "enum"}, {k: "string"}
  const INTS = ["u8", "u16", "u32", "u64", "u128", "usize", "i8", "i16", "i32", "i64", "i128", "isize"];
  const BITS = { u8: 8, u16: 16, u32: 32, u64: 64, u128: 128, usize: 32, i8: 8, i16: 16, i32: 32, i64: 64, i128: 128, isize: 32 };
  const signed = (t) => t.startsWith("i");
  const I = (t) => ({ k: "int", t });
  // (f32: the fifth set, docs/FUZZ.md)
  const scalar = () => chance(0.8) ? I(pick(INTS)) : chance(0.5) ? { k: "bool" } : chance(0.7) ? { k: "f64" } : { k: "f32" };
  const flt = (t) => t.k === "f64" || t.k === "f32";
  const structs = [];
  const nstructs = 1 + int(3);
  for (let i = 0; i < nstructs; i++) {
    const fs = [];
    const nf = 1 + int(4);
    for (let j = 0; j < nf; j++) fs.push(chance(0.75) ? scalar() : chance(0.5) ? { k: "arr", e: I(pick(INTS)), n: 1 + int(4) } : i > 0 && chance(0.5) ? { k: "struct", i: int(i) } : { k: "opt", e: I(pick(INTS)) });
    structs.push(fs);
  }
  const enumPay = [I(pick(INTS)), { k: "struct", i: int(nstructs) }, I(pick(INTS))];
  const anyType = (d = 0) => {
    const r = rnd();
    // (cells, maps and chars: fuzz/gen.mjs's second set, docs/FUZZ.md)
    if (d <= 1 && r < 0.05) return { k: "rc", e: I(pick(INTS)) };
    if (d <= 1 && r < 0.09) return { k: "map", kt: I(pick(INTS)), vt: I(pick(INTS)) };
    // (hash maps and sets, deques and heaps: the fifth set)
    if (d <= 1 && r < 0.12) return { k: "hmap", kt: I(pick(INTS)), vt: I(pick(INTS)) };
    if (d <= 1 && r < 0.14) return { k: "hset", e: I(pick(INTS)) };
    if (d <= 1 && r < 0.16) return { k: "deque", e: I(pick(INTS)) };
    if (d <= 1 && r < 0.18) return { k: "heap", e: I(pick(INTS)) };
    if (r < 0.21) return { k: "char" };
    if (d > 1 || r < 0.5) return scalar();
    if (r < 0.58) return { k: "tuple", a: scalar(), b: scalar() };
    if (r < 0.66) return { k: "arr", e: scalar(), n: 1 + int(5) };
    if (r < 0.76) return { k: "vec", e: chance(0.7) ? scalar() : { k: "struct", i: int(nstructs) } };
    if (r < 0.84) return { k: "opt", e: chance(0.7) ? scalar() : { k: "struct", i: int(nstructs) } };
    if (r < 0.92) return { k: "struct", i: int(nstructs) };
    if (r < 0.97) return { k: "enum" };
    return { k: "string" };
  };
  const ts = (t) => {
    switch (t.k) {
      case "int": return t.t;
      case "bool": return "bool";
      case "f64": return "f64";
      case "f32": return "f32";
      case "hmap": return `HashMap<${ts(t.kt)}, ${ts(t.vt)}>`;
      case "hset": return `HashSet<${ts(t.e)}>`;
      case "deque": return `VecDeque<${ts(t.e)}>`;
      case "heap": return `BinaryHeap<${ts(t.e)}>`;
      case "tuple": return `(${ts(t.a)}, ${ts(t.b)})`;
      case "arr": return `[${ts(t.e)}; ${t.n}]`;
      case "vec": return `Vec<${ts(t.e)}>`;
      case "opt": return `Option<${ts(t.e)}>`;
      case "struct": return `S${t.i}`;
      case "enum": return "E";
      case "string": return "String";
      case "char": return "char";
      case "rc": return `Rc<RefCell<${ts(t.e)}>>`;
      case "map": return `BTreeMap<${ts(t.kt)}, ${ts(t.vt)}>`;
      // (values with a destructor that prints: the sixth set)
      case "dd": return "D";
      case "dvec": return "Vec<D>";
      case "dopt": return "Option<D>";
      case "drc": return "Rc<D>";
      case "dbox": return "Box<D>";
      case "dpair": return "(D, D)";
      case "dn": return "N";
    }
  };
  const same = (a, b) => ts(a) === ts(b);
  const copy = (t) => t.k === "int" || t.k === "bool" || flt(t) || t.k === "char" || (t.k === "tuple" && copy(t.a) && copy(t.b)) || (t.k === "arr" && copy(t.e)) || (t.k === "opt" && copy(t.e)) || (t.k === "struct" && structs[t.i].every(copy));
  const ord = (t) => t.k === "int" || t.k === "bool" || t.k === "char" || (t.k === "tuple" && ord(t.a) && ord(t.b));

  // ---- literals
  const intLit = (t) => {
    const b = BITS[t];
    if (chance(0.1)) return `${t}::${pick(["MAX", "MIN"])}`;
    const r = rnd();
    const big = b > 32 && r < 0.3;
    // (a negative literal in parentheses: `-5i32.f()` is `-(5i32.f())`)
    if (signed(t)) { const m = big ? 2 ** 40 : 2 ** Math.min(b - 1, 31) - 1, n = `${big ? BigInt(int(m)) * 1000003n : int(m)}${t}`; return int(2) ? `(-${n})` : n; }
    const m = big ? 2 ** 40 : 2 ** Math.min(b, 32) - 1;
    return `${big ? BigInt(int(m)) * 1000003n : int(Math.min(m, 4294967295))}${t}`;
  };
  // (typed, `0.1f64`: a method on an untyped float literal is ambiguous)
  const floatLit = (ft = "f64") => pick(["0.0f64", "1.0f64", "(-2.5f64)", "0.1f64", "3.75f64", "1e10f64", "(-1e-5f64)", "123.456f64", "f64::MAX", "f64::MIN_POSITIVE", "16777217.0f64", "(-0.0f64)"]).replaceAll("f64", ft);

  // ---- scope: [{name, t, mut}]
  let scope = [];
  let counter = 0;
  const fresh = (p = "v") => `${p}${counter++}`;
  const vars = (t, pred = () => true) => scope.filter((v) => same(v.t, t) && pred(v));
  const use = (v) => (copy(v.t) ? v.name : `${v.name}.clone()`);

  // ---- expressions of type t
  const expr = (t, d = 0) => {
    const vs = vars(t);
    if (vs.length && chance(d > 2 ? 0.7 : 0.35)) return use(pick(vs));
    if (d > 3) return lit(t, d);
    switch (t.k) {
      case "int": return intExpr(t.t, d);
      case "bool": return boolExpr(d);
      case "f64": return floatExpr(d);
      case "f32": return floatExpr(d, "f32");
      case "hmap": { const n = int(4); return n === 0 ? "HashMap::new()" : `HashMap::from([${Array.from({ length: n }, () => `(${expr(t.kt, d + 1)}, ${expr(t.vt, d + 1)})`).join(", ")}])`; }
      case "hset": { const v = pick(scope.filter((v) => v.t.k === "vec" && same(v.t.e, t.e)).concat([null])); return v && chance(0.5) ? `${v.name}.iter().copied().collect::<HashSet<_>>()` : `HashSet::from([${Array.from({ length: int(4) }, () => expr(t.e, d + 1)).join(", ")}])`; }
      case "deque": return `VecDeque::from(vec![${Array.from({ length: int(4) }, () => expr(t.e, d + 1)).join(", ")}])`;
      case "heap": return `BinaryHeap::from(vec![${Array.from({ length: int(5) }, () => expr(t.e, d + 1)).join(", ")}])`;
      case "tuple": return `(${expr(t.a, d + 1)}, ${expr(t.b, d + 1)})`;
      case "arr": return chance(0.5) && copy(t.e) ? `[${expr(t.e, d + 1)}; ${t.n}]` : `[${Array.from({ length: t.n }, () => expr(t.e, d + 1)).join(", ")}]`;
      case "vec": { const n = 1 + int(4); return chance(0.2) && ord(t.e) ? `{ let mut w = vec![${Array.from({ length: n }, () => expr(t.e, d + 1)).join(", ")}]; w.sort(); w }` : `vec![${Array.from({ length: n }, () => expr(t.e, d + 1)).join(", ")}]`; }
      case "opt": return chance(0.3) ? "None" : `Some(${expr(t.e, d + 1)})`;
      case "struct": return `S${t.i} { ${structs[t.i].map((f, j) => `f${j}: ${expr(f, d + 1)}`).join(", ")} }`;
      case "enum": { const c = int(3); return c === 0 ? "E::A" : c === 1 ? `E::B(${expr(enumPay[0], d + 1)})` : `E::C { x: ${expr(enumPay[2], d + 1)}, y: ${expr(enumPay[1], d + 1)} }`; }
      case "string": {
        const sv = pick(scope.filter((v) => v.t.k === "string").concat([null])), cv = pick(scope.filter((v) => v.t.k === "char").concat([null]));
        switch (int(7)) {
          case 0: return `String::from(${JSON.stringify(pick(["", "a", "héllo", "z€y", "abc def", "  Mixed Case\t", "ß😀ü"]))})`;
          case 1: return `format!("{:?}-{}", ${expr(anyScalarT(), d + 1)}, ${expr(I("u32"), d + 1)})`;
          case 2: return sv ? `${sv.name}.to_uppercase()` : `W(${expr(I(pick(INTS)), d + 1)}).show()`;
          case 3: return sv ? `${sv.name}.replace(${JSON.stringify(pick(["a", "é", " ", "l"]))}, ${JSON.stringify(pick(["", "xy", "€"]))})` : `String::new()`;
          case 4: return sv ? `${sv.name}.chars().rev().collect::<String>()` : `${expr({ k: "char" }, d + 1)}.to_string()`;
          case 5: return sv ? `${sv.name}.split_whitespace().collect::<Vec<_>>().join("_")` : `W(${expr({ k: "char" }, d + 1)}).show()`;
          default: return sv ? `${sv.name}.chars().take(${int(4)}).chain(${cv ? cv.name : "'!'"}.to_lowercase()).collect::<String>()` : `"abc".repeat(${int(3)})`;
        }
      }
      case "char": switch (int(5)) {
        case 0: return pick(["'a'", "'Z'", "'é'", "'€'", "'😀'", "'0'", "' '", "'ß'"]);
        case 1: return `char::from_u32(${expr(I("u32"), d + 1)} % 0x110000).unwrap_or('?')`;
        case 2: return `((b'a' + (${expr(I("u8"), d + 1)} % 26)) as char)`;
        case 3: return `${expr({ k: "char" }, d + 1)}.to_ascii_uppercase()`;
        default: return `char::from_digit(${expr(I("u32"), d + 1)} % 16, 16).unwrap_or('-')`;
      }
      case "rc": return `Rc::new(RefCell::new(${expr(t.e, d + 1)}))`;
      case "map": { const n = int(4); return n === 0 ? "BTreeMap::new()" : `BTreeMap::from([${Array.from({ length: n }, () => `(${expr(t.kt, d + 1)}, ${expr(t.vt, d + 1)})`).join(", ")}])`; }
    }
  };
  const anyScalarT = () => chance(0.7) ? I(pick(INTS)) : { k: "bool" };
  const lit = (t, d) => {
    switch (t.k) {
      case "int": return intLit(t.t);
      case "bool": return pick(["true", "false"]);
      case "f64": return floatLit();
      case "f32": return floatLit("f32");
      default: return expr(t, 1); // aggregates of literals are built anyway; depth is reset rarely
    }
  };
  const intExpr = (t, d) => {
    const s = signed(t), b = BITS[t], x = () => expr(I(t), d + 1);
    const r = int(24);
    switch (r) {
      case 0: return `${x()}.wrapping_add(${x()})`;
      case 1: return `${x()}.wrapping_sub(${x()})`;
      case 2: return `${x()}.wrapping_mul(${x()})`;
      case 3: return `(${x()} ^ ${x()})`;
      case 4: return `(${x()} & ${x()})`;
      case 5: return `(${x()} | ${x()})`;
      case 6: return `${x()}.wrapping_shl(${expr(I("u32"), d + 1)})`;
      case 7: return `${x()}.wrapping_shr(${expr(I("u32"), d + 1)})`;
      case 8: return `${x()}.rotate_left(${expr(I("u32"), d + 1)} % ${b})`;
      case 9: return s ? `${x()}.wrapping_div(${x()} | 1)` : `(${x()} / (${x()} | 1))`;
      case 10: return s ? `${x()}.wrapping_rem(${x()} | 1)` : `(${x()} % (${x()} | 1))`;
      case 11: return `${x()}.checked_add(${x()}).unwrap_or(${intLit(t)})`;
      case 12: return `${x()}.saturating_sub(${x()})`;
      case 13: return `(${expr(I(pick(INTS)), d + 1)} as ${t})`;
      case 14: return `(${expr({ k: "bool" }, d + 1)} as ${t})`;
      case 15: return `(${expr({ k: pick(["f64", "f32"]) }, d + 1)} as ${t})`;
      case 16: return `(${x()}.count_ones() as ${t})`;
      case 17: return `(${x()}.leading_zeros() as ${t})`;
      case 18: return `if ${boolExpr(d + 1)} { ${x()} } else { ${x()} }`;
      case 19: { const v = pick(scope.filter((v) => v.t.k === "vec" || v.t.k === "arr") .concat([null])); if (!v) return x(); return v.t.k === "vec" ? `(${v.name}.len() as ${t})` : `(${v.t.n} as ${t})`; }
      case 20: return s ? `${x()}.wrapping_abs()` : `${x()}.reverse_bits()`;
      case 21: { const r = moreInt(t, d); return r ?? `${x()}.wrapping_add(${x()}).max(${x()})`; }
      case 22: case 23: if (ovf) {
        const small = () => chance(0.7) ? `${int(10)}${t}` : x();
        const v = pick(scope.filter((v) => v.t.k === "vec" && v.t.e.k === "int" && v.t.e.t === t).concat([null]));
        // (a value shifted down to a half or a quarter of its bits, mostly: multiplied or raised, it then rarely overflows)
        const half = () => chance(0.8) ? `(${x()} >> ${b >> 1})` : x(), quarter = () => chance(0.8) ? `(${x()} >> ${b - (b >> 2)})` : x();
        return pick([`(${x()} + ${small()})`, `(${x()} - ${small()})`, `(${half()} * ${small()})`, `(${x()} / (${x()} | 1))`, `(${x()} % (${x()} | 1))`,
          s ? `(-${x()})` : `(${x()} + 1)`, `(${x()} << (${expr(I("u32"), d + 1)} % ${b + 2}))`, `(${x()} >> (${expr(I("u32"), d + 1)} % ${b + 2}))`,
          s ? `${x()}.abs()` : `${quarter()}.pow(${int(4)})`, `{ let mut a: ${t} = ${half()}; a += ${small()}; a *= ${int(3)}; a }`,
          v ? `${v.name}.iter().sum::<${t}>()` : `(${x()} + ${small()})`, v ? `${v.name}.iter().take(2).map(|y| y >> ${b - (b >> 2)}).product::<${t}>()` : `(${half()} * ${small()})`,
          `[${x()}, ${small()}].iter().sum::<${t}>()`]); }
        return `${x()}.wrapping_add(${x()}).max(${x()})`;
      default: return `${x()}.wrapping_add(${x()}).max(${x()})`;
    }
  };
  // an integer of type t from the second set's values: a cell, a map, a char, a string, a slice's methods
  const moreInt = (t, d) => {
    const of = (k, pred = () => true) => pick(scope.filter((v) => v.t.k === k && pred(v)).concat([null]));
    switch (int(22)) {
      // (the seventh set: control flow and errors; labeled breaks and continues, while let, slice and range patterns,
      // `?` on Result and Option in functions and closures, early returns from closures, combinators)
      case 19: { const x = expr(I(t), d + 1), k = int(5); const v = of("vec", (v) => v.t.e.k === "int" && v.t.e.t === t); return pick([
        `{ let x: ${t} = ${x}; let mut i = 0u32; let mut acc: ${t} = ${intLit(t)}; 'outer: loop { i += 1; for j in 0..4u32 { if (i * 7 + j) % 5 == ${k} { break 'outer acc.wrapping_add(j as ${t}) } if j == i % 4 { continue 'outer } acc = acc.wrapping_mul(3).wrapping_add(x) } if i > 6 { break acc } } }`,
        v ? `{ let mut st = ${v.name}.clone(); let mut acc = 0 as ${t}; while let Some(x) = st.pop() { if x % 2 == 0 { continue } acc = acc.wrapping_add(x); if acc > ${intLit(t)} { break } } acc }` : `{ let mut n: ${t} = ${x}; let mut c = 0 as ${t}; while n != 0 && c < 70 { n = n / 2; c += 1 } c }`,
        v ? `match ${v.name}.as_slice() { [] => ${intLit(t)}, [x] => *x, [x, y] => x.wrapping_add(*y), [first, .., last] if first < last => *last, [first, rest @ ..] => first.wrapping_sub(rest.len() as ${t}) }` : `match [${x}, ${expr(I(t), d + 1)}] { [a, b] if a < b => b, [a, _] => a }`,
        `match ${x} { 0 => ${intLit(t)}, n @ 1..=9 => n.wrapping_mul(2), n if n % 2 == 0 => n / 2, n => n.wrapping_sub(1) }`,
        `match (${expr({ k: "bool" }, d + 1)}, ${x} % 3) { (true, 0) => 1 as ${t}, (false, r) if r == 1 => r, (_, r) => r.wrapping_add(5) }`,
        `(|| -> ${t} { let x: ${t} = ${x}; for i in 0..5u32 { if (i as ${t}) == x % 5 { return (i as ${t}).wrapping_mul(3) } } 7 })()`]); }
      case 20: { const a = expr(I("u32"), d + 1), b = expr(I("u32"), d + 1), p = expr(I("i64"), d + 1), q = expr(I("i64"), d + 1); return pick([
        `(chk32(${a}, ${b}).unwrap_or_else(|e| e.len() as u32) as ${t})`,
        `(match chk64(${p}, ${q}) { Ok(v) => v, Err(e) => e.len() as i64 } as ${t})`,
        `(chk32(${a}, ${b}).map(|v| v ^ 1).and_then(|v| chk32(v, 3)).unwrap_or(9) as ${t})`,
        `((|| -> Option<u32> { let a = ${a}.checked_mul(${b})?; let c = a.checked_sub(17)?; Some(c.rotate_left(3)) })().unwrap_or(4) as ${t})`,
        `(first_odd(&[${a}, ${b}, ${expr(I("u32"), d + 1)}]).unwrap_or(2) as ${t})`,
        `(${a}.checked_div(${b}).filter(|q| q % 2 == 0).map_or(6, |q| q) as ${t})`,
        `(parse_pos(${JSON.stringify(pick(["12", " 7 ", "-3", "x1", "", "99999999999999999999", "+4"]))}).map_or_else(|e| e.code(), |n| n) as ${t})`]); }
      case 21: { const v = of("vec", (v) => v.t.e.k === "int" && v.t.e.t === t); if (!v) return null; const x = intLit(t); return pick([
        `${v.name}.iter().position(|y| *y > ${x}).and_then(|i| ${v.name}.get(i + 1)).copied().unwrap_or(${intLit(t)})`,
        `${v.name}.iter().try_fold(0 as ${t}, |a, y| a.checked_add(*y)).unwrap_or(${intLit(t)})`,
        `${v.name}.iter().map(|y| y.checked_mul(2).ok_or(1u8)).collect::<Result<Vec<${t}>, u8>>().map(|w| w.len() as ${t}).unwrap_or(0)`,
        `(${v.name}.iter().copied().find_map(|y| if y % 3 == 1 { Some(y) } else { None }).unwrap_or(${intLit(t)}))`]); }
      // (the fifth set: hash maps and sets, deques, heaps; traits with consts and default methods, generic over them;
      // an iterator of our own, closures returned and boxed; Ord; parsing)
      case 15: { const v = of("hmap", (v) => v.t.vt.t === t), w = of("hset"), q = of("deque", (v) => v.t.e.t === t), h = of("heap", (v) => v.t.e.t === t); return pick([
        v && `(*${v.name}.get(&${expr(v.t.kt, d + 1)}).unwrap_or(&${intLit(t)}))`,
        v && `${v.name}.values().fold(0 as ${t}, |a, x| a.wrapping_add(*x))`,
        v && `(${v.name}.contains_key(&${expr(v.t.kt, d + 1)}) as ${t})`,
        w && `(${w.name}.len() as ${t})`,
        w && `(${w.name}.contains(&${expr(w.t.e, d + 1)}) as ${t})`,
        w && `${w.name}.iter().fold(0 as ${t}, |a, x| a ^ (*x as ${t}))`,
        q && `${q.name}.front().copied().unwrap_or(${intLit(t)})`,
        q && `${q.name}.iter().rev().fold(0 as ${t}, |a, x| a.rotate_left(3) ^ *x)`,
        q && `${q.name}.get(${expr(I("usize"), d + 1)} % (${q.name}.len() + 1)).copied().unwrap_or(${intLit(t)})`,
        h && `${h.name}.peek().copied().unwrap_or(${intLit(t)})`,
        h && `${h.name}.clone().into_sorted_vec().iter().fold(0 as ${t}, |a, x| a.wrapping_mul(3).wrapping_add(*x))`,
      ].filter(Boolean).concat([null])); }
      case 16: { const v = of("vec", (v) => v.t.e.k === "int"); return pick([
        `(${expr(I(t), d + 1)}.dbl() as ${t})`,
        `(<${t} as Tw>::K as ${t})`,
        v ? `(gtw(&${v.name}) as ${t})` : `(gtw(&[${expr(I(t), d + 1)}, ${expr(I(t), d + 1)}]) as ${t})`,
        `(Ctr { n: ${expr(I("u32"), d + 1)} % 9, step: ${expr(I("u32"), d + 1)} }.filter(|x| x % 3 != 0).fold(0u32, |a, b| a.wrapping_add(b)) as ${t})`,
        `(Ctr { n: ${expr(I("u32"), d + 1)} % 7, step: 3 }.zip(Ctr { n: 5, step: ${expr(I("u32"), d + 1)} }).map(|(a, b)| a ^ b).last().unwrap_or(1) as ${t})`]); }
      case 17: { const a = expr(I("u64"), d + 1), b = expr(I("u64"), d + 1); return pick([
        `(mk(${a})(${b}) as ${t})`,
        `{ let fs: Vec<Box<dyn Fn(u64) -> u64>> = vec![Box::new(mk(${a})), Box::new(|x: u64| x.rotate_left(5)), Box::new(mk(7))]; fs.iter().fold(${b}, |a, f| f(a)) as ${t} }`,
        `((${expr(I(t), d + 1)}, ${expr({ k: "bool" }, d + 1)}).cmp(&(${expr(I(t), d + 1)}, ${expr({ k: "bool" }, d + 1)})) as i8 as ${t})`,
        `(${expr(I(t), d + 1)}.partial_cmp(&${expr(I(t), d + 1)}).map_or(9, |o| o as i8) as ${t})`]); }
      case 18: { const x = expr(I(t), d + 1); return pick([
        `${x}.to_string().parse::<${t}>().unwrap()`,
        // (a signed value's {:x} is its two's complement bits: parsed back as the unsigned type of its width)
        `(${t.replace(/^i/, "u")}::from_str_radix(&format!("{:x}", ${x}), 16).unwrap() as ${t})`,
        `"${pick(["12", "-7", "300", "0x1f", "", "+5", " 4", "99999999999999999999"])}".parse::<${t}>().unwrap_or(${intLit(t)})`]); }
      // (the fourth set: raw pointers and addresses, all in bounds; docs/FUZZ.md)
      case 12: { const v = of("vec", (v) => v.t.e.k === "int" && v.t.e.t === t) ?? of("arr", (v) => v.t.e.k === "int" && v.t.e.t === t); if (!v) return null; const n = v.t.k === "vec" ? `${v.name}.len()` : `${v.t.n}`, i = expr(I("usize"), d + 1), j = expr(I("usize"), d + 1); return pick([
        `{ let p = ${v.name}.as_ptr(); let i: usize = ${i}; unsafe { *p.add(i % ${n}) } }`,
        `{ let p = ${v.name}.as_ptr(); let (i, j): (usize, usize) = (${i} % ${n}, ${j} % ${n}); unsafe { p.add(i).offset_from(p.add(j)) as ${t} } }`,
        `{ let i: usize = ${i} % ${n}; ((&${v.name}[i] as *const ${t} as usize - ${v.name}.as_ptr() as usize) / std::mem::size_of::<${t}>()) as ${t} }`,
        `{ let n = ${n}; let s = unsafe { std::slice::from_raw_parts(${v.name}.as_ptr(), n) }; s.iter().fold(0 as ${t}, |a, x| a.wrapping_add(*x)) }`,
        `{ let i: usize = ${i} % ${n}; unsafe { std::ptr::read(${v.name}.as_ptr().add(i)) } }`,
        `((${v.name}.as_ptr().wrapping_add(${n}) > ${v.name}.as_ptr()) as ${t})`]); }
      case 13: { const v = of("vec", (v) => v.t.e.k === "struct") ?? of("arr", (v) => v.t.e.k === "struct"); if (!v) return null; const n = v.t.k === "vec" ? `${v.name}.len()` : `${v.t.n}`, S = `S${v.t.e.i}`, i = expr(I("usize"), d + 1); return pick([
        `{ let i: usize = ${i} % ${n}; ((&${v.name}[i] as *const ${S} as usize - ${v.name}.as_ptr() as usize) / std::mem::size_of::<${S}>()) as ${t} }`,
        `{ let i: usize = ${i} % ${n}; let e = &${v.name}[i]; ((&e.f0 as *const _ as usize - ${v.name}.as_ptr() as usize) / std::mem::size_of::<${S}>()) as ${t} }`,
        `{ let (i, j): (usize, usize) = (${i} % ${n}, ${expr(I("usize"), d + 1)} % ${n}); (((&${v.name}[i] as *const ${S}) < (&${v.name}[j] as *const ${S})) as ${t}) }`]); }
      case 14: { const sv = of("struct"); if (!sv) return null; const S = `S${sv.t.i}`, j = int(structs[sv.t.i].length); return pick([
        `(((&${sv.name}.f${j} as *const _ as usize - &${sv.name} as *const ${S} as usize) == std::mem::offset_of!(${S}, f${j})) as ${t})`,
        `(std::mem::size_of::<${S}>() as ${t})`,
        `(std::mem::align_of::<${S}>() as ${t})`]); }
      case 9: { const v = of("vec", (v) => v.t.e.k === "int" && v.t.e.t === t); const w = v && (of("vec", (w) => w.t.e.k === "int" && w.t.e.t === t) ?? v); return v ? pick([
        `${v.name}.iter().zip(${w.name}.iter()).map(|(a, b)| a ^ b).fold(0 as ${t}, |a, x| a.wrapping_add(x))`,
        `${v.name}.iter().scan(0 as ${t}, |s, x| { *s = s.wrapping_add(*x); Some(*s) }).last().unwrap_or(0)`,
        `(${v.name}.iter().take_while(|x| x.count_ones() > 2).count() as ${t})`,
        `${v.name}.iter().skip_while(|x| **x < ${intLit(t)}).fold(0 as ${t}, |a, x| a ^ x)`,
        `${v.name}.iter().flat_map(|x| [*x, x.rotate_left(1)]).fold(0 as ${t}, |a, x| a.wrapping_mul(3).wrapping_add(x))`,
        `${v.name}.iter().step_by(2).copied().fold(0 as ${t}, |a, x| a.wrapping_sub(x))`,
        `(*${v.name}.iter().min_by_key(|x| x.count_ones()).unwrap())`]) : null; }
      case 10: { const x = expr(I(t), d + 1), y = expr(I(t), d + 1); return `{ let mut c = { let mut s = ${intLit(t)}; move |x: ${t}| { s = s.wrapping_add(x).rotate_left(1); s } }; let a = c(${x}); a ^ c(${y}) }`; }
      case 11: { const v = of("vec", (v) => v.t.e.k === "int" && v.t.e.t === t); return v ? `{ let mut w = ${v.name}.clone(); w.sort_by_key(|x| x.leading_zeros()); w[0] }` : null; }
      case 0: { const v = of("rc", (v) => v.t.e.t === t); return v ? `(*${v.name}.borrow())` : null; }
      case 1: { const v = of("rc"); return v ? `(Rc::strong_count(&${v.name}) as ${t})` : null; }
      case 2: { const v = of("map", (v) => v.t.vt.t === t); return v ? `(*${v.name}.get(&${expr(v.t.kt, d + 1)}).unwrap_or(&${intLit(t)}))` : null; }
      case 3: { const v = of("map"); return v ? (chance(0.5) ? `(${v.name}.len() as ${t})` : `${v.name}.keys().fold(0 as ${t}, |a, k| a.wrapping_mul(31).wrapping_add(*k as ${t}))`) : null; }
      case 4: { const v = of("char"); return v ? (chance(0.5) ? `(${v.name} as u32 as ${t})` : `(${v.name}.len_utf8() as ${t})`) : null; }
      case 5: { const v = of("string"); return v ? pick([`(${v.name}.len() as ${t})`, `(${v.name}.chars().count() as ${t})`, `${v.name}.bytes().fold(0 as ${t}, |a, b| a.wrapping_add(b as ${t}))`, `(${v.name}.find('a').unwrap_or(99) as ${t})`]) : null; }
      case 6: { const v = of("vec", (v) => v.t.e.k === "int" && v.t.e.t === t); return v ? pick([`${v.name}.iter().rev().fold(0 as ${t}, |a, x| a.rotate_left(1) ^ *x)`, `(${v.name}.windows(2).filter(|w| w[0] < w[1]).count() as ${t})`, `(${v.name}.contains(&${intLit(t)}) as ${t})`, `(${v.name}.iter().position(|x| *x > ${intLit(t)}).unwrap_or(7) as ${t})`, `${v.name}.chunks(2).map(|c| c[0]).fold(0 as ${t}, |a, x| a.wrapping_add(x))`, `${v.name}.iter().max().copied().unwrap_or(${intLit(t)})`, `gmax(&${v.name})`, `${v.name}[..(${expr(I("usize"), d + 1)} % (${v.name}.len() + 1))].iter().fold(0 as ${t}, |a, x| a ^ x)`, `${v.name}[(${expr(I("usize"), d + 1)}) % ${v.name}.len()]`]) : null; }
      case 7: { const v = of("arr", (v) => v.t.e.k === "int" && v.t.e.t === t); return v ? pick([`${v.name}.iter().copied().fold(0 as ${t}, |a, x| a.wrapping_sub(x))`, `gmax(&${v.name})`, `${v.name}.iter().rev().skip(1).copied().next().unwrap_or(${intLit(t)})`]) : null; }
      default: { const v = of("vec", (v) => v.t.e.k === "struct"); return v ? `(${v.name}.len() as ${t})` : null; }
    }
  };
  const boolExpr = (d) => {
    const t = I(pick(INTS)), x = () => expr(t, d + 1);
    switch (int(8)) {
      case 0: return `(${x()} < ${x()})`;
      case 1: return `(${x()} == ${x()})`;
      case 2: return `(${expr({ k: "bool" }, d + 1)} && ${expr({ k: "bool" }, d + 1)})`;
      case 3: return `!${expr({ k: "bool" }, d + 1)}`;
      case 4: { const k = pick(["f64", "f32"]), f = () => expr({ k }, d + 1); return pick([`(${f()} <= ${f()})`, `${f()}.is_nan()`, `(${f()}.total_cmp(&${f()}) == std::cmp::Ordering::Less)`]); }
      case 5: { const v = pick(scope.filter((v) => v.t.k === "opt").concat([null])); return v ? `${v.name}.is_some()` : `(${x()} >= ${x()})`; }
      case 6: { const v = pick(scope.filter((v) => v.t.k === "enum").concat([null])); return v ? `matches!(${v.name}, E::B(_))` : `(${x()} != ${x()})`; }
      default: return pick(["true", "false"]);
    }
  };
  const floatExpr = (d, ft = "f64") => {
    const f = () => expr({ k: ft }, d + 1);
    switch (int(11)) {
      case 9: return `(${expr({ k: ft === "f64" ? "f32" : "f64" }, d + 1)} as ${ft})`;
      // (not powi: its precision is documented as unspecified, and natively depends on what the optimizer folds)
      case 10: return pick([`${f()}.mul_add(${f()}, ${f()})`, `${f()}.round()`, `${f()}.trunc()`, `(${f()}.min(${f()}) + 0.0)`, `${f()}.clamp(-1e3, 1e3)`, `"${pick(["1.5", "-0.25", "1e3", "inf", "NaN", "x"])}".parse::<${ft}>().unwrap_or(0.5)`]);
      case 0: return `(${f()} + ${f()})`;
      case 1: return `(${f()} * ${f()})`;
      case 2: return `(${f()} - ${f()})`;
      case 3: return `(${f()} / ${f()})`;
      case 4: return `(${expr(I(pick(INTS)), d + 1)} as ${ft})`;
      case 5: return `${f()}.abs().sqrt()`;
      case 6: return `${f()}.floor()`;
      // (+ 0.0: of two equal arguments, +0.0 and -0.0, max and min may give either, as Rust's docs say)
      case 7: return `(${f()}.max(${f()}) + 0.0)`;
      default: return floatLit(ft);
    }
  };

  // ---- statements (one per line where possible, so that the reducer can take lines away)
  const out = [];
  // a value printed with a format spec its type supports (fuzz/gen.mjs's third set): Rust's formatting, which the JS
  // output carries in its own code
  const spec = (t) => {
    if (!t) return "{:?}";
    switch (t.k) {
      case "int": return pick(["{}", "{:?}", "{:x}", "{:#X}", "{:o}", "{:#b}", "{:>14}", "{:<6}|", "{:^11}", "{:+}", "{:012}", "{:e}", "{:#010x}"]);
      case "f64": case "f32": return pick(["{}", "{:?}", "{:.3}", "{:e}", "{:>14.2}", "{:+.1}", "{:E}", "{:.0}", "{:<10.4}|", "{:.2e}", "{:>12.3E}"]);
      case "bool": case "char": return pick(["{}", "{:?}", "{:>6}", "{:-^7}"]);
      case "string": return pick(["{}", "{:?}", "{:>8}|", "{:.2}", "{:*<9}", "{:^10.3}"]);
      default: return pick(["{:?}", "{:?}", "{:#?}"]);
    }
  };
  // (a hash map or set printed sorted: its order is random natively)
  const say = (name) => {
    const v = scope.find((x) => x.name === name);
    if (v && (v.t.k === "hmap" || v.t.k === "hset")) { out.push(`println!("${name} {:?}", { let mut s: Vec<_> = ${name}.iter().collect(); s.sort(); s });`); return }
    if (v && v.t.k === "heap") { out.push(`println!("${name} {:?}", ${name}.clone().into_sorted_vec());`); return }
    out.push(`println!("${name} ${spec(v?.t)}", ${name});`);
  };
  const letStmt = (t, mut = chance(0.4)) => {
    const name = fresh();
    out.push(`let ${mut ? "mut " : ""}${name}: ${ts(t)} = ${expr(t)};`);
    scope.push({ name, t, mut });
    say(name);
    return name;
  };
  const stmt = (depth) => {
    const muts = scope.filter((v) => v.mut && !isDrop(v.t));
    const r = int(37);
    if (r >= 27 && r < 32) { dropStmt(depth); return }
    // (the ninth set: references to struct elements stored in memory and read back, their addresses taken: docs/STORED.md)
    if (r >= 35 && structs.length) {
      let v = pick(scope.filter((v) => (v.t.k === "vec" || v.t.k === "arr") && v.t.e.k === "struct").concat([null]));
      // (none yet: one made here)
      if (!v) { const t = { k: "vec", e: { k: "struct", i: int(structs.length) } }; letStmtRaw(t, expr(t)); v = scope[scope.length - 1]; }
      storedRefs(v); return;
    }
    // (the seventh set: Results printed with their errors, let-else, a shadowed variable in a block)
    if (r === 32) { letStmtRaw({ k: "string" }, pick([`format!("{:?}", parse_pos(${JSON.stringify(pick(["12", "-3", "x1", "", " 5", "+0"]))}))`, `format!("{:?}", chk32(${expr(I("u32"))}, ${expr(I("u32"))}))`, `format!("{:?}", chk64(${expr(I("i64"))}, ${expr(I("i64"))}))`, `format!("{:?}", "${pick(["300", "-1", "2a", "", "1e3", "4294967296"])}".parse::<${pick(INTS)}>())`, `format!("{:?}", "${pick(["1.5", "nan", "x", "", "-inf", "1e400"])}".parse::<f64>())`, `format!("{:?}", "${pick(["true", "False", "1", ""])}".parse::<bool>())`, `format!("{:?}", "${pick(["a", "ab", ""])}".parse::<char>())`])); return }
    if (r === 33) { const t = I(pick(INTS)); out.push(`for _ in 0..1 { let Some(q) = ${expr(t)}.checked_div(${expr(t)}) else { println!("le none"); continue }; println!("le {}", q); }`); return }
    if (r === 34) { const v = pick(scope.filter((v) => v.t.k === "int")); if (v) { out.push(`{ let ${v.name} = ${v.name}.wrapping_add(1); let ${v.name} = ${v.name}.rotate_left(1); println!("shadow {}", ${v.name}); }`); say(v.name); return } }
    if (r < 6 || !scope.length) { letStmt(anyType()); return }
    // (the value first: one that borrows the variable, `*v.borrow()`, would keep it borrowed while it is assigned)
    if (r === 6 && muts.length) { const v = pick(muts); out.push(`{ let x: ${ts(v.t)} = ${expr(v.t)}; ${v.name} = x; }`); say(v.name); return }
    if (r === 7) { const v = pick(muts.filter((v) => v.t.k === "vec").concat([null])); if (v) { out.push(`${v.name}.push(${expr(v.t.e)});`); say(v.name); return } }
    if (r === 8) { const v = pick(muts.filter((v) => v.t.k === "vec" && ord(v.t.e)).concat([null])); if (v) { out.push(`${v.name}.${pick(["sort()", "reverse()", "dedup()", "sort_unstable()"])};`); say(v.name); return } }
    if (r === 9) { const v = pick(muts.filter((v) => v.t.k === "arr").concat([null])); if (v) { out.push(`${v.name}[(${expr(I("usize"))}) % ${v.t.n}] = ${expr(v.t.e)};`); say(v.name); return } }
    if (r === 10) { const v = pick(muts.filter((v) => v.t.k === "struct").concat([null])); if (v) { const j = int(structs[v.t.i].length); out.push(`${v.name}.f${j} = ${expr(structs[v.t.i][j])};`); say(v.name); return } }
    if (r === 11 && depth < 2) {
      out.push(`if ${boolExpr(1)} {`); const saved = scope; scope = [...scope]; stmt(depth + 1); stmt(depth + 1); scope = saved;
      out.push(`} else {`); scope = [...saved]; stmt(depth + 1); scope = saved; out.push(`}`); return
    }
    if (r === 12 && depth < 2) {
      const i = fresh("i"); out.push(`for ${i} in 0..${1 + int(4)}u32 {`); const saved = scope, savedLoop = curLoop; curLoop = ++loops; scope = [...scope, { name: i, t: I("u32"), mut: false }]; stmt(depth + 1); stmt(depth + 1); scope = saved; curLoop = savedLoop; out.push(`}`); return
    }
    if (r === 13) { const v = pick(scope.filter((v) => v.t.k === "vec" && v.t.e.k === "int").concat([null])); if (v) { const t = v.t.e.t; letStmtRaw(I(t), `${v.name}.iter().fold(${intLit(t)}, |acc, x| acc.wrapping_add(*x).rotate_left(3))`); return } }
    if (r === 14) { const v = pick(scope.filter((v) => v.t.k === "vec" && v.t.e.k === "int").concat([null])); if (v) { const t = v.t.e.t; letStmtRaw({ k: "vec", e: I(t) }, `${v.name}.iter().enumerate().filter(|(i, _)| i % 2 == 0).map(|(_, x)| x.wrapping_mul(3)).collect()`); return } }
    if (r === 15) { const v = pick(scope.filter((v) => v.t.k === "opt" && v.t.e.k === "int").concat([null])); if (v) { const t = v.t.e.t; letStmtRaw(I(t), `match ${v.name} { Some(x) if x > ${intLit(t)} => x, Some(x) => x.wrapping_add(1), None => ${intLit(t)} }`); return } }
    if (r === 16) { const v = pick(scope.filter((v) => v.t.k === "enum").concat([null])); if (v) { const t = enumPay[0].t; letStmtRaw(I(t), `match &${v.name} { E::A => ${intLit(t)}, E::B(x) => x.wrapping_add(${intLit(t)}), E::C { x, .. } => *x as ${t} }`); return } }
    if (r === 17 && fns.length) { const f = pick(fns); callFn(f); return }
    if (r === 18) { const v = pick(scope.filter((v) => v.t.k === "rc").concat([null])); if (v) { if (chance(0.5)) { const w = fresh(); out.push(`let ${w} = Rc::clone(&${v.name});`); out.push(`{ let x = ${expr(v.t.e)}; *${w}.borrow_mut() = x; }`); } else out.push(`{ let mut b = ${v.name}.borrow_mut(); *b = b.wrapping_add(${intLit(v.t.e.t)}); }`); say(v.name); return } }
    if (r === 19) { const v = pick(muts.filter((v) => v.t.k === "map").concat([null])); if (v) { const k = expr(v.t.kt); out.push(pick([`${v.name}.insert(${k}, ${expr(v.t.vt)});`, `${v.name}.remove(&${k});`, `{ let e = ${v.name}.entry(${k}).or_insert(${intLit(v.t.vt.t)}); *e = e.wrapping_add(1); }`, `${v.name}.retain(|k, v| (*k as u64) % 3 != 0 || *v > ${intLit(v.t.vt.t)});`])); say(v.name); return } }
    if (r === 20) { const v = pick(muts.filter((v) => v.t.k === "string").concat([null])); if (v) { out.push(pick([`${v.name}.push(${expr({ k: "char" })});`, `${v.name}.push_str(&${expr({ k: "string" })});`, `${v.name}.insert(0, ${expr({ k: "char" })});`, `${v.name} = ${v.name}.trim().to_string();`, `${v.name}.retain(|c| c != 'a');`])); say(v.name); return } }
    // (the fourth set: writes through raw pointers, ptr::swap, mem::swap/replace/take, Rc identity)
    if (r === 22) { const v = pick(muts.filter((v) => (v.t.k === "vec" || v.t.k === "arr") && copy(v.t.e)).concat([null])); if (v) { const n = v.t.k === "vec" ? `${v.name}.len()` : `${v.t.n}`, e = expr(v.t.e), a = expr(I("usize")), b = expr(I("usize"));
      out.push(`{ let e: ${ts(v.t.e)} = ${e}; let (a, b): (usize, usize) = (${a}, ${b}); let n = ${n}; let p = ${v.name}.as_mut_ptr(); unsafe { ` + pick([`*p.add(a % n) = e;`, `std::ptr::swap(p.add(a % n), p.add(b % n));`, `std::ptr::write(p.add(b % n), e);`, `let x = std::ptr::read(p.add(a % n)); *p.add(b % n) = x;`]) + " } }"); say(v.name); return } }
    if (r === 23) { const t = anyType(1), vs = scope.filter((v) => v.mut && same(v.t, t)); if (vs.length >= 2) { const [x, y] = [vs[0], vs[1]]; out.push(pick([`std::mem::swap(&mut ${x.name}, &mut ${y.name});`, `{ let old = std::mem::replace(&mut ${x.name}, ${y.name}.clone()); ${y.name} = old; }`])); say(x.name); say(y.name); return }
      const v = pick(muts.filter((v) => v.t.k === "vec" || v.t.k === "string").concat([null])); if (v) { letStmtRaw(v.t, `std::mem::take(&mut ${v.name})`); say(v.name); out.push(`${v.name} = ${expr(v.t)};`); say(v.name); return } }
    if (r === 24) { const v = pick(scope.filter((v) => v.t.k === "rc").concat([null])); if (v) { const w = fresh(); out.push(`let ${w} = Rc::clone(&${v.name});`); letStmtRaw({ k: "bool" }, `Rc::ptr_eq(&${v.name}, &${w}) && Rc::as_ptr(&${v.name}) == Rc::as_ptr(&${w}) && !Rc::ptr_eq(&${v.name}, &Rc::new(RefCell::new(${expr(v.t.e)})))`); return } }
    if (r === 25) { const v = pick(muts.filter((v) => ["hmap", "hset", "deque", "heap"].includes(v.t.k)).concat([null])); if (v) {
      const k = v.t.k === "hmap" ? expr(v.t.kt) : expr(v.t.e), lt = v.t.k === "hmap" ? v.t.vt.t : v.t.e.t;
      out.push(`{ let k: ${ts(v.t.k === "hmap" ? v.t.kt : v.t.e)} = ${k}; ` + pick({
        hmap: () => [`${v.name}.insert(k, ${expr(v.t.vt)});`, `${v.name}.remove(&k);`, `*${v.name}.entry(k).or_insert(${intLit(lt)}) ^= 1;`, `${v.name}.retain(|k, v| (*k as u64) % 3 != 0 || *v > ${intLit(lt)});`],
        hset: () => [`${v.name}.insert(k);`, `${v.name}.remove(&k);`, `${v.name}.retain(|x| (*x as u64) % 2 == 0);`, `${v.name} = ${v.name}.union(&HashSet::from([k])).copied().collect();`],
        deque: () => [`${v.name}.push_front(k);`, `${v.name}.push_back(k);`, `${v.name}.pop_front();`, `if !${v.name}.is_empty() { ${v.name}.rotate_left(1); }`, `${v.name}.make_contiguous().sort();`],
        heap: () => [`${v.name}.push(k);`, `${v.name}.pop();`, `${v.name}.extend([k, k]);`],
      }[v.t.k]()) + " }"); say(v.name); return } }
    if (r === 26) { const v = pick(muts.filter((v) => v.t.k === "vec" && v.t.e.k === "struct" && structs[v.t.e.i].every(ord)).concat([null])); if (v) { out.push(pick([`${v.name}.sort_by(|a, b| b.cmp(a));`, `${v.name}.sort();`, `${v.name}.dedup();`])); say(v.name); return } }
    if (r === 21) { const v = pick(muts.filter((v) => v.t.k === "vec").concat([null])); if (v) {
      // (the operands first: an index read from the vector itself while it is borrowed mutably is an error)
      // (and the length: `v.swap(..)` borrows `v` through DerefMut before its arguments are evaluated)
      const n = "n", a = expr(I("usize")), b = expr(I("usize")), e = expr(v.t.e);
      out.push(`{ let a: usize = ${a}; let b: usize = ${b}; let e: ${ts(v.t.e)} = ${e}; let n = ${v.name}.len(); ` + pick([`${v.name}.swap(a % ${n}, b % ${n});`, `${v.name}.rotate_left(a % ${n});`, `${v.name}.insert(a % (${n} + 1), e);`, `${v.name}.truncate(1 + a % ${n});`, `${v.name}.extend_from_slice(&[e]);`, ...(v.t.e.k === "int" ? [`${v.name}.retain(|x| x.count_ones() % 2 == 0); ${v.name}.push(e);`] : [])]) + " }");
      say(v.name); return } }
    letStmt(anyType());
  };
  // ---- the sixth set: when values are dropped. `D(n)` prints `drop n` when dropped, `N` its own line and then its
  // fields'. Rust fixes the order: at the end of each scope in reverse order of declaration, a temporary at the end of
  // its statement, an overwritten value when it is overwritten, a value moved only on one path by its drop flag. The
  // generator keeps what is moved (never used again, even after the block it was moved in), and a value is moved only
  // in the loop it was declared in (one declared outside would be moved in an earlier iteration).
  const isDrop = (t) => ["dd", "dvec", "dopt", "drc", "dbox", "dpair", "dn"].includes(t.k);
  const moved = new Set();
  let loops = 0, curLoop = 0, did = 0;
  const D = () => `D(${++did})`;
  const live = (k, pred = () => true) => scope.filter((v) => v.t.k === k && !moved.has(v.name) && pred(v));
  const movable = (v) => v.loop === curLoop;
  const dlet = (k, e, mut = chance(0.6)) => { const name = fresh("d"); out.push(`let ${mut ? "mut " : ""}${name}: ${ts({ k })} = ${e};`); scope.push({ name, t: { k }, mut, loop: curLoop }); return name; };
  const show = (name) => out.push(`println!("${name} {:?}", ${name});`);
  const dropStmt = (depth) => {
    const cond = () => boolExpr(1);
    const pk = (k, pred) => pick(live(k, pred).concat([null]));
    switch (int(12)) {
      case 0: { const k = pick(["dd", "dvec", "dopt", "drc", "dbox", "dpair", "dn"]);
        const e = { dd: () => D(), dvec: () => `vec![${Array.from({ length: int(4) }, D).join(", ")}]`, dopt: () => chance(0.8) ? `Some(${D()})` : "None", drc: () => `Rc::new(${D()})`, dbox: () => `Box::new(${D()})`, dpair: () => `(${D()}, ${D()})`, dn: () => `N { id: ${++did}, kids: vec![${D()}, ${D()}], tail: ${D()} }` }[k]();
        show(dlet(k, e)); return }
      // temporaries: dropped at the end of their statement, the last made first
      case 1: out.push(pick([`println!("t {}", ${D()}.0);`, `let _ = ${D()};`, `{ let x = ${D()}.0 + make(${++did}).0; println!("x {}", x); }`, `println!("t {:?}", (${D()}, pass(${D()})).1);`, `let _x = consume(${D()}) + consume(make(${++did}));`])); return
      case 2: { const v = pk("dd"); if (!v) break;
        const opts = [];
        if (v.mut) opts.push(() => { out.push(`${v.name} = ${D()};`); show(v.name); });
        if (v.mut) opts.push(() => { const y = dlet("dd", `std::mem::replace(&mut ${v.name}, ${D()})`); show(y); show(v.name); });
        if (movable(v)) opts.push(
          () => { out.push(`drop(${v.name});`); moved.add(v.name); },
          () => { out.push(`println!("c {}", consume(${v.name}));`); moved.add(v.name); },
          () => { const y = dlet("dd", v.name); moved.add(v.name); show(y); },
          () => { out.push(`if ${cond()} { drop(${v.name}); }`); moved.add(v.name); },
          () => { out.push(`let f = move || ${v.name}.0 * 2; println!("f {}", f());`); moved.add(v.name); },
          () => { const y = dlet("dd", `pass(${v.name})`); moved.add(v.name); show(y); });
        if (!opts.length) break;
        pick(opts)(); return }
      case 3: case 4: { const v = pk("dvec", (v) => v.mut); if (!v) break;
        out.push(pick([`${v.name}.push(${D()});`, `let _ = ${v.name}.pop();`, `if let Some(d) = ${v.name}.pop() { println!("popped {}", d.0); }`, `${v.name}.truncate(${int(3)});`, `${v.name}.clear();`,
          `if !${v.name}.is_empty() { ${v.name}.remove(0); }`, `if !${v.name}.is_empty() { let d = ${v.name}.swap_remove(0); println!("sr {}", d.0); }`, `${v.name}.retain(|d| d.0 % 2 == 0);`, `${v.name}.insert(0, ${D()});`,
          `{ let n = 1.min(${v.name}.len()); ${v.name}.drain(..n); }`, `${v.name}.extend([${D()}, ${D()}]);`, `${v.name} = vec![${D()}];`, `${v.name}.sort_by_key(|d| d.0 % 3);`, `${v.name}.dedup_by_key(|d| d.0 % 2);`]));
        show(v.name); return }
      case 5: { const v = pk("dopt"); if (!v) break;
        const opts = [];
        if (v.mut) opts.push(() => { const y = dlet("dopt", `${v.name}.take()`); show(y); show(v.name); }, () => { out.push(`let _ = ${v.name}.replace(${D()});`); show(v.name); }, () => { out.push(`${v.name} = None;`); show(v.name); },
          () => { out.push(`if ${v.name}.is_none() { ${v.name} = Some(${D()}); }`); show(v.name); }, () => { out.push(`let _ = ${v.name}.get_or_insert_with(|| ${D()});`); show(v.name); });
        opts.push(() => out.push(`if let Some(d) = ${v.name}.as_ref() { println!("some {}", d.0); }`));
        if (movable(v)) opts.push(() => { out.push(`println!("m {}", match ${v.name} { Some(d) => consume(d), None => 0 });`); moved.add(v.name); }, () => { const y = dlet("dd", `${v.name}.unwrap_or(${D()})`); moved.add(v.name); show(y); });
        pick(opts)(); return }
      case 6: { const v = pk("drc"); if (!v) break;
        const opts = [() => { const y = dlet("drc", `Rc::clone(&${v.name})`, false); out.push(`println!("rc {}", Rc::strong_count(&${y}));`); }];
        if (movable(v)) opts.push(() => { out.push(`drop(${v.name});`); moved.add(v.name); }, () => { out.push(`println!("rc {:?}", Rc::try_unwrap(${v.name}).map(|d| d.0).map_err(|r| Rc::strong_count(&r)));`); moved.add(v.name); });
        pick(opts)(); return }
      case 7: { const v = pk("dbox"); if (!v) break;
        const opts = [() => { out.push(`println!("b {}", ${v.name}.0);`); }];
        if (v.mut) opts.push(() => { out.push(`*${v.name} = ${D()};`); show(v.name); });
        if (movable(v)) opts.push(() => { const y = dlet("dd", `*${v.name}`); moved.add(v.name); show(y); }, () => { out.push(`drop(${v.name});`); moved.add(v.name); });
        pick(opts)(); return }
      case 8: { const v = pk("dpair"); if (!v) break;
        const opts = [];
        if (v.mut) opts.push(() => { out.push(`${v.name}.${int(2)} = ${D()};`); show(v.name); }, () => { out.push(`std::mem::swap(&mut ${v.name}.0, &mut ${v.name}.1);`); show(v.name); });
        // (a partial move: the other half is dropped at the end of the scope)
        if (movable(v)) opts.push(() => { const y = dlet("dd", `${v.name}.${int(2)}`); moved.add(v.name); show(y); }, () => { out.push(`let (a, b) = ${v.name}; println!("ab {} {}", b.0, a.0);`); moved.add(v.name); });
        if (!opts.length) break;
        pick(opts)(); return }
      case 9: { const v = pk("dn"); if (!v) break;
        const opts = [() => out.push(`println!("n {} {}", ${v.name}.id, ${v.name}.kids.len());`)];
        if (v.mut) opts.push(() => { out.push(`${v.name}.kids.push(${D()});`); show(v.name); }, () => { out.push(`${v.name}.tail = ${D()};`); show(v.name); }, () => { out.push(`${v.name}.kids.reverse();`); show(v.name); });
        if (movable(v)) opts.push(() => { out.push(`drop(${v.name});`); moved.add(v.name); }, () => { const y = dlet("dvec", `std::mem::take(&mut { ${v.name} }.kids)`); moved.add(v.name); show(y); });
        pick(opts)(); return }
      // a block of its own: what is declared in it is dropped at its end
      case 10: if (depth < 2) { out.push(`{`); const saved = scope; scope = [...scope]; dropStmt(depth + 1); dropStmt(depth + 1); stmt(depth + 1); scope = saved; out.push(`}`); out.push(`println!("block end");`); return } break;
      // a value made in a loop, each iteration's dropped at its end (or kept in a vector declared outside)
      case 11: if (depth < 2) { const v = pk("dvec", (v) => v.mut); const i = fresh("i"); out.push(`for ${i} in 0..${1 + int(3)}u32 {`); const saved = scope, savedLoop = curLoop; curLoop = ++loops; scope = [...scope];
        const d = dlet("dd", `D(${++did} * 100 + ${i})`); if (v && chance(0.5)) { out.push(`${v.name}.push(${d});`); moved.add(d); } dropStmt(depth + 1);
        scope = saved; curLoop = savedLoop; out.push(`}`); return } break;
    }
    show(dlet("dd", D()));
  };
  const letStmtRaw = (t, e) => { const name = fresh(); out.push(`let ${name}: ${ts(t)} = ${e};`); scope.push({ name, t, mut: false }); say(name); };

  // ---- functions: by value, by reference, by mutable reference; and a trait with impls called through dyn
  const fns = [];
  const fnDefs = [];
  const nfns = int(4);
  for (let k = 0; k < nfns; k++) {
    const ps = Array.from({ length: 1 + int(3) }, () => ({ t: anyType(1), how: pick(["val", "ref", "mut"]) }));
    const ret = scalar();
    const saved = scope, savedOut = out.length;
    scope = ps.map((p, i) => ({ name: `p${i}`, t: p.t, mut: false, how: p.how }));
    // (parameters by reference read through `*` for scalars, `.clone()` for the rest: as values in the body)
    const reads = scope.map((v) => v.how === "val" ? null : `let ${v.name}_v: ${ts(v.t)} = ${copy(v.t) ? `*${v.name}` : `${v.name}.clone()`};`).filter(Boolean);
    const body = [];
    const local = scope.map((v) => ({ name: v.how === "val" ? v.name : `${v.name}_v`, t: v.t, mut: false }));
    scope = local;
    const muts = ps.map((p, i) => p.how === "mut" ? `*p${i} = ${expr(p.t)};` : null).filter(Boolean);
    body.push(...reads, ...muts, `${expr(ret)}`);
    scope = saved; out.length = savedOut;
    const sig = ps.map((p, i) => `p${i}: ${p.how === "val" ? "" : p.how === "ref" ? "&" : "&mut "}${ts(p.t)}`).join(", ");
    fnDefs.push(`#[inline(never)]\nfn f${k}(${sig}) -> ${ts(ret)} {\n    ${body.join("\n    ")}\n}`);
    fns.push({ k, ps, ret });
  }
  const callFn = (f) => {
    // (a variable borrowed mutably by one argument is used by no other; one borrowed shared is not borrowed mutably)
    const mutTaken = new Set(), shared = new Set();
    const plan = f.ps.map((p) => {
      if (p.how === "mut") { const v = pick(vars(p.t, (v) => v.mut && !mutTaken.has(v.name) && !shared.has(v.name)).concat([null])); if (v) mutTaken.add(v.name); return v; }
      if (p.how === "ref") { const v = pick(vars(p.t, (v) => !mutTaken.has(v.name)).concat([null])); if (v) shared.add(v.name); return v; }
      return null;
    });
    const avoid = (v) => !mutTaken.has(v.name);
    const savedScope = scope; scope = scope.filter(avoid);
    const args = f.ps.map((p, i) => {
      const v = plan[i];
      if (p.how === "val") return expr(p.t);
      if (p.how === "ref") return v ? `&${v.name}` : `&${expr(p.t)}`;
      // (no mutable variable to lend: a temporary, `&mut { .. }`, as `&mut v` of an immutable one is an error)
      return v ? `&mut ${v.name}` : `&mut { ${expr(p.t)} }`;
    });
    scope = savedScope;
    letStmtRaw(f.ret, `f${f.k}(${args.join(", ")})`);
    for (const [i, p] of f.ps.entries()) if (p.how === "mut" && /^&mut v\d+$/.test(args[i])) say(args[i].slice(5));
  };

  // the ninth set: references to elements of a Vec or array of structs, kept in memory (a Vec<&S>, an Option field, a
  // Cell, a RefCell'd Vec filled by iteration, made from raw element pointers, fields of elements) and read back; each
  // one's index found from its address (`(address - start) / size`), orders, equality, sets and maps of addresses
  function storedRefs(v) {
    const S = `S${v.t.e.i}`, V = v.name, I = int(7), J = int(7), K = int(7);
    const nested = structs[v.t.e.i].map((f, j) => [f, j]).filter(([f]) => f.k === "struct");
    const bodies = [
      `let refs: Vec<&${S}> = vec![&${V}[${I} % n], &${V}[${J} % n], &${V}[${K} % n]]; println!("stored {:?}", refs.iter().map(|r| at(r)).collect::<Vec<_>>());`,
      `struct H<'a> { r: Option<&'a ${S}>, k: u8 } let h = H { r: ${V}.get(${I} % n), k: ${int(9)} }; println!("held {:?} {}", h.r.map(|r| at(r)), h.k);`,
      `let c: std::cell::Cell<Option<&${S}>> = std::cell::Cell::new(None); c.set(Some(&${V}[${I} % n])); if let Some(r) = c.get() { c.set(${V}.get((at(r) + ${J}) % n)); } println!("cell {:?}", c.get().map(|r| at(r)));`,
      `let rc: RefCell<Vec<&${S}>> = RefCell::new(Vec::new()); for (k, e) in ${V}.iter().enumerate() { if k % 2 == ${I} % 2 { rc.borrow_mut().push(e) } } println!("iter {:?}", rc.borrow().iter().map(|r| at(r)).collect::<Vec<_>>());`,
      `let p = ${V}.as_ptr(); let refs: Vec<&${S}> = (0..n).rev().map(|k| unsafe { &*p.add(k) }).collect(); println!("raw {:?}", refs.iter().map(|r| at(r)).collect::<Vec<_>>());`,
      `let mut refs: Vec<&${S}> = ${V}.iter().rev().collect(); refs.sort_by_key(|r| *r as *const ${S} as usize); println!("sorted {:?}", refs.iter().map(|r| at(r)).collect::<Vec<_>>());`,
      `let refs: Vec<&${S}> = vec![&${V}[${I} % n], &${V}[${J} % n]]; println!("eq {} {} {}", std::ptr::eq(refs[0], &${V}[${I} % n]), std::ptr::eq(refs[0], refs[1]), (refs[0] as *const ${S}) < (refs[1] as *const ${S}));`,
      `let set: HashSet<*const ${S}> = ${V}.iter().chain(${V}.iter().take(${I} % n)).map(|r| r as *const ${S}).collect(); let mut m: HashMap<usize, usize> = HashMap::new(); for r in ${V}.iter() { let l = m.len(); m.insert(at(r), l); } println!("set {} map {:?}", set.len(), { let mut s: Vec<_> = m.into_iter().collect(); s.sort(); s });`,
    ];
    if (nested.length) { const [f, j] = pick(nested); bodies.push(`let fs: Vec<&S${f.i}> = ${V}.iter().map(|e| &e.f${j}).collect(); println!("fields {:?}", fs.iter().map(|f| (((*f as *const S${f.i} as usize - base) / sz, (*f as *const S${f.i} as usize - base) % sz == std::mem::offset_of!(${S}, f${j})))).collect::<Vec<_>>());`); }
    out.push(`{ let n = ${V}.len(); let base = ${V}.as_ptr() as usize; let sz = std::mem::size_of::<${S}>(); if n > 0 && sz > 0 { let at = |p: &${S}| (p as *const ${S} as usize - base) / sz; ${pick(bodies)} } }`);
  }

  const nst = 6 + int(22);
  for (let i = 0; i < nst; i++) stmt(0);
  // some programs end in a panic: its message, location and exit code are compared too
  if (chance(0.1)) {
    const pv = pick(scope.filter((v) => v.t.k === "vec").concat([null]));
    out.push(pick([
      pv ? `let _ = ${pv.name}[${pv.name}.len() + ${int(3)}];` : `let _ = [1u8, 2][${2 + int(3)} + ${expr(I("usize"))} % 2];`,
      `let o: Option<u32> = None; println!("{}", o.unwrap());`,
      `panic!("fuzz panic {} {:?}", ${expr(I(pick(INTS)))}, ${expr({ k: "bool" })});`,
      `let r: Result<u8, String> = Err(format!("e{}", ${expr(I("u32"))})); println!("{}", r.expect("expected ok"));`,
      `let z = ${expr(I("u32"))} & 0; println!("{}", 7u32 / z);`,
      `let c = RefCell::new(${intLit("i32")}); let _a = c.borrow_mut(); let _b = c.borrow_mut();`,
    ]));
  }
  // a trait object: two impls over two of the values, called through `dyn`
  const tr = I(pick(INTS)).t;
  out.push(`let objs: Vec<Box<dyn Tr>> = vec![Box::new(T1(${intLit(tr)})), Box::new(T2(${intLit(tr)}, ${intLit(tr)}))];`);
  out.push(`println!("dyn {:?}", objs.iter().map(|o| o.go(${intLit(tr)})).collect::<Vec<_>>());`);

  const decl = [
    "#![allow(unused, overflowing_literals, arithmetic_overflow, unused_parens, unused_comparisons, unconditional_panic, clippy::all)]",
    "use std::rc::Rc;\nuse std::cell::RefCell;\nuse std::collections::{BTreeMap, BinaryHeap, HashMap, HashSet, VecDeque};",
    // (the fifth set: a trait with a const and a default method, for every integer type; an iterator; closures returned)
    "trait Tw { const K: u32; fn tw(&self) -> u64; fn dbl(&self) -> u64 { self.tw().wrapping_mul(2).wrapping_add(Self::K as u64) } }",
    "macro_rules! tw { ($($t:ty => $k:expr),*) => { $(impl Tw for $t { const K: u32 = $k; fn tw(&self) -> u64 { (*self as u64).rotate_left($k) ^ (std::mem::size_of::<$t>() as u64) } })* } }",
    "tw!(u8 => 1, u16 => 2, u32 => 3, u64 => 4, u128 => 5, usize => 6, i8 => 7, i16 => 8, i32 => 9, i64 => 10, i128 => 11, isize => 12);",
    "#[inline(never)]\nfn gtw<T: Tw>(v: &[T]) -> u64 { v.iter().map(|x| x.dbl()).fold(T::K as u64, |a, b| a.wrapping_add(b)) }",
    "struct Ctr { n: u32, step: u32 }\nimpl Iterator for Ctr { type Item = u32; fn next(&mut self) -> Option<u32> { if self.n == 0 { None } else { self.n -= 1; Some(self.n.wrapping_mul(self.step)) } } }",
    "fn mk(k: u64) -> impl Fn(u64) -> u64 { move |x| x.wrapping_mul(k) ^ (k >> 3) }",
    // (the seventh set: errors passed on with `?`, a custom error made From std's)
    "#[inline(never)]\nfn chk32(x: u32, y: u32) -> Result<u32, String> { let a = x.checked_add(y).ok_or_else(|| format!(\"add {x} {y}\"))?; let b = if a % 3 == 0 { return Err(format!(\"div3 {a}\")) } else { a }; Ok(b.wrapping_mul(2)) }",
    "#[inline(never)]\nfn chk64(x: i64, y: i64) -> Result<i64, String> { let a = x.checked_mul(y).ok_or(\"mul\")?; let b = a.checked_rem(7).ok_or_else(|| String::from(\"rem\"))?; if b < 0 { Err(format!(\"neg {b}\"))? } Ok(a ^ b) }",
    "fn first_odd(v: &[u32]) -> Option<u32> { let x = v.iter().find(|x| *x % 2 == 1)?; Some(x.wrapping_mul(3)) }",
    "#[derive(Debug)]\nenum Er { Parse(std::num::ParseIntError), Neg(i64) }\nimpl From<std::num::ParseIntError> for Er { fn from(e: std::num::ParseIntError) -> Er { Er::Parse(e) } }\nimpl Er { fn code(&self) -> i64 { match self { Er::Parse(e) => format!(\"{e}\").len() as i64, Er::Neg(n) => *n } } }",
    "#[inline(never)]\nfn parse_pos(s: &str) -> Result<i64, Er> { let n: i64 = s.trim().parse()?; if n < 0 { return Err(Er::Neg(n)) } Ok(n) }",
    // (the sixth set: values that say when they are dropped)
    "#[derive(Debug)]\nstruct D(u32);\nimpl Drop for D { fn drop(&mut self) { println!(\"drop {}\", self.0); } }",
    "#[derive(Debug)]\nstruct N { id: u32, kids: Vec<D>, tail: D }\nimpl Drop for N { fn drop(&mut self) { println!(\"drop N{} {}\", self.id, self.kids.len()); } }",
    "#[inline(never)]\nfn consume(d: D) -> u32 { d.0 }",
    "#[inline(never)]\nfn make(n: u32) -> D { let a = D(n); let _b = D(n + 1000); a }",
    "fn pass(d: D) -> D { let _t = D(d.0 + 2000); d }",
    "#[inline(never)]\nfn gmax<T: PartialOrd + Copy>(v: &[T]) -> T { let mut m = v[0]; for &x in v { if x > m { m = x } } m }",
    "struct W<T>(T);\nimpl<T: std::fmt::Debug> W<T> { fn show(&self) -> String { format!(\"W({:?})\", self.0) } }",
    ...structs.map((fs, i) => `#[derive(Debug, Clone, PartialEq${fs.every(copy) ? ", Copy" : ""}${fs.every(ord) ? ", PartialOrd, Eq, Ord" : ""})]\nstruct S${i} { ${fs.map((f, j) => `f${j}: ${ts(f)}`).join(", ")} }`),
    `#[derive(Debug, Clone, PartialEq)]\nenum E { A, B(${ts(enumPay[0])}), C { x: ${ts(enumPay[2])}, y: ${ts(enumPay[1])} } }`,
    `trait Tr { fn go(&self, x: ${tr}) -> ${tr}; }`,
    `struct T1(${tr});\nimpl Tr for T1 { fn go(&self, x: ${tr}) -> ${tr} { x.wrapping_add(self.0) } }`,
    `struct T2(${tr}, ${tr});\nimpl Tr for T2 { fn go(&self, x: ${tr}) -> ${tr} { x.wrapping_mul(self.0) ^ self.1 } }`,
    ...fnDefs,
  ];
  return `// fuzz/gen.mjs, seed ${seed}\n${ovf ? "// rustc-flags: -C overflow-checks=on\n" : ""}${decl.join("\n")}\nfn main() {\n    ${out.join("\n    ")}\n}\n`;
}

if (import.meta.url === `file://${process.argv[1]}`) process.stdout.write(generate(Number(process.argv[2] ?? 1)));
