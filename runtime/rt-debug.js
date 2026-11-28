
// ---- debug builds only (bin/limonite.mjs appends this with LIMONITE_SOURCE_MAP): how DevTools shows Rust values. Custom
// formatters: DevTools → Settings → Preferences → Console → "Enable custom formatters". Text (a String's bytes, when
// they are UTF-8) shows as a string; a vector as its length and elements; port's Value as what it holds; a Lazuli
// Signal as its latest value (lazuli's facade keeps them in globalThis.__lazuliSignals, in debug builds).
{
  const utf8 = new TextDecoder("utf-8", { fatal: true });
  const textOf = (o) => {
    if (o instanceof Text) return $str(o);
    if (o instanceof Slice && o.b instanceof Uint8Array) { try { return utf8.decode(o.b.subarray(o.o, o.o + o.len)); } catch { return null; } }
    return null;
  };
  const named = (o, re) => re.test(o?.constructor?.name ?? "");
  const str = (t) => ["span", { style: "color: #e06c75" }, JSON.stringify(t)];
  const shown = (x) => { if (x !== null && typeof x === "object") { const t = textOf(x); if (t !== null) return str(t); return ["object", { object: x }]; } return ["span", {}, typeof x === "string" ? JSON.stringify(x) : String(x)]; };
  const elements = (o) => { const out = []; for (let i = 0; i < o.len; i++) out.push(o.b[o.o + i]); return out; };
  const signal = (o) => named(o, /^Signal(\$\d+)?$/) && typeof o.id === "number" && "gen" in o && globalThis.__lazuliSignals?.has(o.id);
  // one console line, read differently by the setting: off, the object's own text says how to turn it on; on, the
  // formatter shows that it is on (Chrome and Firefox have custom formatters; Safari does not)
  const HINT = Symbol("lazuli formatters hint");
  const hint = { "Lazuli debug build: to see Rust values as Rust (strings, signals), turn on custom formatters":
    "Chrome: DevTools Settings → Preferences → Console → Enable custom formatters; Firefox: Settings → Advanced settings → Enable custom formatters" };
  Object.defineProperty(hint, HINT, { value: true });
  const formatter = {
    header(o) {
      if (o === null || typeof o !== "object") return null;
      if (o[HINT]) return ["span", { style: "color: #6c9bd8" }, "Lazuli debug build: Rust values are shown as Rust (custom formatters are on)"];
      const t = textOf(o);
      if (t !== null) return str(t);
      if (signal(o)) return ["span", {}, "Signal ", shown(globalThis.__lazuliSignals.get(o.id))];
      if (named(o, /^Value(\$\d+)?$/) && "ty" in o && "v" in o) return shown(o.v);
      if (o instanceof Slice && !(o.b instanceof Uint8Array)) return ["span", {}, `${o instanceof Vec ? "Vec" : "Slice"} (${o.len})`];
      return null;
    },
    hasBody(o) { return o instanceof Slice && !o[HINT] && textOf(o) === null && o.len > 0; },
    body(o) { return ["ol", { style: "margin: 0; padding-left: 2em" }, ...elements(o).map((x) => ["li", {}, shown(x)])]; },
  };
  (globalThis.devtoolsFormatters ??= []).push(formatter);
  if (typeof window !== "undefined") console.log(hint);
}
