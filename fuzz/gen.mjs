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

  // ---- types: {k: "int", t: "u8"..}, {k: "bool"}, {k: "f64"}, {k: "tuple", a, b}, {k: "arr", e, n}, {k: "vec", e},
  // {k: "opt", e}, {k: "struct", i}, {k: "enum"}, {k: "string"}
  const INTS = ["u8", "u16", "u32", "u64", "u128", "usize", "i8", "i16", "i32", "i64", "i128", "isize"];
  const BITS = { u8: 8, u16: 16, u32: 32, u64: 64, u128: 128, usize: 32, i8: 8, i16: 16, i32: 32, i64: 64, i128: 128, isize: 32 };
  const signed = (t) => t.startsWith("i");
  const I = (t) => ({ k: "int", t });
  const scalar = () => chance(0.8) ? I(pick(INTS)) : chance(0.5) ? { k: "bool" } : { k: "f64" };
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
      case "tuple": return `(${ts(t.a)}, ${ts(t.b)})`;
      case "arr": return `[${ts(t.e)}; ${t.n}]`;
      case "vec": return `Vec<${ts(t.e)}>`;
      case "opt": return `Option<${ts(t.e)}>`;
      case "struct": return `S${t.i}`;
      case "enum": return "E";
      case "string": return "String";
    }
  };
  const same = (a, b) => ts(a) === ts(b);
  const copy = (t) => t.k === "int" || t.k === "bool" || t.k === "f64" || (t.k === "tuple" && copy(t.a) && copy(t.b)) || (t.k === "arr" && copy(t.e)) || (t.k === "opt" && copy(t.e)) || (t.k === "struct" && structs[t.i].every(copy));
  const ord = (t) => t.k === "int" || t.k === "bool" || (t.k === "tuple" && ord(t.a) && ord(t.b));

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
  const floatLit = () => pick(["0.0f64", "1.0f64", "(-2.5f64)", "0.1f64", "3.75f64", "1e10f64", "(-1e-5f64)", "123.456f64", "f64::MAX", "f64::MIN_POSITIVE"]);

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
      case "tuple": return `(${expr(t.a, d + 1)}, ${expr(t.b, d + 1)})`;
      case "arr": return chance(0.5) && copy(t.e) ? `[${expr(t.e, d + 1)}; ${t.n}]` : `[${Array.from({ length: t.n }, () => expr(t.e, d + 1)).join(", ")}]`;
      case "vec": { const n = 1 + int(4); return chance(0.2) && ord(t.e) ? `{ let mut w = vec![${Array.from({ length: n }, () => expr(t.e, d + 1)).join(", ")}]; w.sort(); w }` : `vec![${Array.from({ length: n }, () => expr(t.e, d + 1)).join(", ")}]`; }
      case "opt": return chance(0.3) ? "None" : `Some(${expr(t.e, d + 1)})`;
      case "struct": return `S${t.i} { ${structs[t.i].map((f, j) => `f${j}: ${expr(f, d + 1)}`).join(", ")} }`;
      case "enum": { const c = int(3); return c === 0 ? "E::A" : c === 1 ? `E::B(${expr(enumPay[0], d + 1)})` : `E::C { x: ${expr(enumPay[2], d + 1)}, y: ${expr(enumPay[1], d + 1)} }`; }
      case "string": return chance(0.5) ? `String::from(${JSON.stringify(pick(["", "a", "héllo", "z€y", "abc def"]))})` : `format!("{:?}-{}", ${expr(anyScalarT(), d + 1)}, ${expr(I("u32"), d + 1)})`;
    }
  };
  const anyScalarT = () => chance(0.7) ? I(pick(INTS)) : { k: "bool" };
  const lit = (t, d) => {
    switch (t.k) {
      case "int": return intLit(t.t);
      case "bool": return pick(["true", "false"]);
      case "f64": return floatLit();
      default: return expr(t, 1); // aggregates of literals are built anyway; depth is reset rarely
    }
  };
  const intExpr = (t, d) => {
    const s = signed(t), b = BITS[t], x = () => expr(I(t), d + 1);
    const r = int(22);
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
      case 15: return `(${expr({ k: "f64" }, d + 1)} as ${t})`;
      case 16: return `(${x()}.count_ones() as ${t})`;
      case 17: return `(${x()}.leading_zeros() as ${t})`;
      case 18: return `if ${boolExpr(d + 1)} { ${x()} } else { ${x()} }`;
      case 19: { const v = pick(scope.filter((v) => v.t.k === "vec" || v.t.k === "arr") .concat([null])); if (!v) return x(); return v.t.k === "vec" ? `(${v.name}.len() as ${t})` : `(${v.t.n} as ${t})`; }
      case 20: return s ? `${x()}.wrapping_abs()` : `${x()}.reverse_bits()`;
      default: return `${x()}.wrapping_add(${x()}).max(${x()})`;
    }
  };
  const boolExpr = (d) => {
    const t = I(pick(INTS)), x = () => expr(t, d + 1);
    switch (int(8)) {
      case 0: return `(${x()} < ${x()})`;
      case 1: return `(${x()} == ${x()})`;
      case 2: return `(${expr({ k: "bool" }, d + 1)} && ${expr({ k: "bool" }, d + 1)})`;
      case 3: return `!${expr({ k: "bool" }, d + 1)}`;
      case 4: { const f = () => expr({ k: "f64" }, d + 1); return `(${f()} <= ${f()})`; }
      case 5: { const v = pick(scope.filter((v) => v.t.k === "opt").concat([null])); return v ? `${v.name}.is_some()` : `(${x()} >= ${x()})`; }
      case 6: { const v = pick(scope.filter((v) => v.t.k === "enum").concat([null])); return v ? `matches!(${v.name}, E::B(_))` : `(${x()} != ${x()})`; }
      default: return pick(["true", "false"]);
    }
  };
  const floatExpr = (d) => {
    const f = () => expr({ k: "f64" }, d + 1);
    switch (int(9)) {
      case 0: return `(${f()} + ${f()})`;
      case 1: return `(${f()} * ${f()})`;
      case 2: return `(${f()} - ${f()})`;
      case 3: return `(${f()} / ${f()})`;
      case 4: return `(${expr(I(pick(INTS)), d + 1)} as f64)`;
      case 5: return `${f()}.abs().sqrt()`;
      case 6: return `${f()}.floor()`;
      case 7: return `${f()}.max(${f()})`;
      default: return floatLit();
    }
  };

  // ---- statements (one per line where possible, so that the reducer can take lines away)
  const out = [];
  const say = (name) => out.push(`println!("${name} {:?}", ${name});`);
  const letStmt = (t, mut = chance(0.4)) => {
    const name = fresh();
    out.push(`let ${mut ? "mut " : ""}${name}: ${ts(t)} = ${expr(t)};`);
    scope.push({ name, t, mut });
    say(name);
    return name;
  };
  const stmt = (depth) => {
    const muts = scope.filter((v) => v.mut);
    const r = int(18);
    if (r < 6 || !scope.length) { letStmt(anyType()); return }
    if (r === 6 && muts.length) { const v = pick(muts); out.push(`${v.name} = ${expr(v.t)};`); say(v.name); return }
    if (r === 7) { const v = pick(muts.filter((v) => v.t.k === "vec").concat([null])); if (v) { out.push(`${v.name}.push(${expr(v.t.e)});`); say(v.name); return } }
    if (r === 8) { const v = pick(muts.filter((v) => v.t.k === "vec" && ord(v.t.e)).concat([null])); if (v) { out.push(`${v.name}.${pick(["sort()", "reverse()", "dedup()", "sort_unstable()"])};`); say(v.name); return } }
    if (r === 9) { const v = pick(muts.filter((v) => v.t.k === "arr").concat([null])); if (v) { out.push(`${v.name}[(${expr(I("usize"))}) % ${v.t.n}] = ${expr(v.t.e)};`); say(v.name); return } }
    if (r === 10) { const v = pick(muts.filter((v) => v.t.k === "struct").concat([null])); if (v) { const j = int(structs[v.t.i].length); out.push(`${v.name}.f${j} = ${expr(structs[v.t.i][j])};`); say(v.name); return } }
    if (r === 11 && depth < 2) {
      out.push(`if ${boolExpr(1)} {`); const saved = scope; scope = [...scope]; stmt(depth + 1); stmt(depth + 1); scope = saved;
      out.push(`} else {`); scope = [...saved]; stmt(depth + 1); scope = saved; out.push(`}`); return
    }
    if (r === 12 && depth < 2) {
      const i = fresh("i"); out.push(`for ${i} in 0..${1 + int(4)}u32 {`); const saved = scope; scope = [...scope, { name: i, t: I("u32"), mut: false }]; stmt(depth + 1); stmt(depth + 1); scope = saved; out.push(`}`); return
    }
    if (r === 13) { const v = pick(scope.filter((v) => v.t.k === "vec" && v.t.e.k === "int").concat([null])); if (v) { const t = v.t.e.t; letStmtRaw(I(t), `${v.name}.iter().fold(${intLit(t)}, |acc, x| acc.wrapping_add(*x).rotate_left(3))`); return } }
    if (r === 14) { const v = pick(scope.filter((v) => v.t.k === "vec" && v.t.e.k === "int").concat([null])); if (v) { const t = v.t.e.t; letStmtRaw({ k: "vec", e: I(t) }, `${v.name}.iter().enumerate().filter(|(i, _)| i % 2 == 0).map(|(_, x)| x.wrapping_mul(3)).collect()`); return } }
    if (r === 15) { const v = pick(scope.filter((v) => v.t.k === "opt" && v.t.e.k === "int").concat([null])); if (v) { const t = v.t.e.t; letStmtRaw(I(t), `match ${v.name} { Some(x) if x > ${intLit(t)} => x, Some(x) => x.wrapping_add(1), None => ${intLit(t)} }`); return } }
    if (r === 16) { const v = pick(scope.filter((v) => v.t.k === "enum").concat([null])); if (v) { const t = enumPay[0].t; letStmtRaw(I(t), `match &${v.name} { E::A => ${intLit(t)}, E::B(x) => x.wrapping_add(${intLit(t)}), E::C { x, .. } => *x as ${t} }`); return } }
    if (r === 17 && fns.length) { const f = pick(fns); callFn(f); return }
    letStmt(anyType());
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

  const nst = 6 + int(22);
  for (let i = 0; i < nst; i++) stmt(0);
  // a trait object: two impls over two of the values, called through `dyn`
  const tr = I(pick(INTS)).t;
  out.push(`let objs: Vec<Box<dyn Tr>> = vec![Box::new(T1(${intLit(tr)})), Box::new(T2(${intLit(tr)}, ${intLit(tr)}))];`);
  out.push(`println!("dyn {:?}", objs.iter().map(|o| o.go(${intLit(tr)})).collect::<Vec<_>>());`);

  const decl = [
    "#![allow(unused, overflowing_literals, unused_parens, unused_comparisons, clippy::all)]",
    ...structs.map((fs, i) => `#[derive(Debug, Clone, PartialEq${fs.every(copy) ? ", Copy" : ""}${fs.every(ord) ? ", PartialOrd, Eq, Ord" : ""})]\nstruct S${i} { ${fs.map((f, j) => `f${j}: ${ts(f)}`).join(", ")} }`),
    `#[derive(Debug, Clone, PartialEq)]\nenum E { A, B(${ts(enumPay[0])}), C { x: ${ts(enumPay[2])}, y: ${ts(enumPay[1])} } }`,
    `trait Tr { fn go(&self, x: ${tr}) -> ${tr}; }`,
    `struct T1(${tr});\nimpl Tr for T1 { fn go(&self, x: ${tr}) -> ${tr} { x.wrapping_add(self.0) } }`,
    `struct T2(${tr}, ${tr});\nimpl Tr for T2 { fn go(&self, x: ${tr}) -> ${tr} { x.wrapping_mul(self.0) ^ self.1 } }`,
    ...fnDefs,
  ];
  return `// fuzz/gen.mjs, seed ${seed}\n${decl.join("\n")}\nfn main() {\n    ${out.join("\n    ")}\n}\n`;
}

if (import.meta.url === `file://${process.argv[1]}`) process.stdout.write(generate(Number(process.argv[2] ?? 1)));
