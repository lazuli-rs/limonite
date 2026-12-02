// lazuli-floating-ui's Rust, lowered by hand to the JS a compiler would write if it knew what the Rust means. Not the
// TypeScript: where the Rust does something the TypeScript doesn't (reads a value once, checks a string, converts to a
// number), this does it too. Each line's tags say what the lowering had to know:
//   V  port::Value is the JS value (truthy() is `!!`, to_number() is `+`, strict_eq is `===`, s()/n()/b() are literals)
//   H  a support.rs helper is the JS construct its docs name (get: `.k`, object: `{}`, rest: `...r`, destructure: the
//      TypeError of destructuring, call_method_opt: `?.()`, awaited: `await`, array: `[]`, sort: Array#sort)
//   E  `?` on Result<_, Thrown> is a JS exception passing through: no code at all
//   A  an async fn whose future becomes a promise at once (spawn_promise) is an `async function`
//   S  &str / String are JS strings (to_string(), format!, slicing by a length the same text gave: plain string ops)
//   C  a Vec<Value> that is only pushed, read and handed out as an array is a JS array
//   L  ...and the JS form differs from the Rust's literal behaviour here (see the note at the end)
import { evaluate, getPaddingObject, rectToClientRect, getSide, getSideAxis, getAlignment, getAlignmentAxis, getAxisLength, getExpandedPlacements, getOppositeAxisPlacements } from "@floating-ui/utils";
import { computeCoordsFromPlacement } from "./computeCoordsFromPlacement";

// support.rs `text`/`as_text`: a value read as a placement must be a string (the TypeScript would fail later, calling
// split on it)                                                                                       [V H]
const text = (v) => { if (typeof v !== "string") throw new TypeError("expected a string, got " + typeof v); return v; };

// ---- detect_overflow.rs
export async function detectOverflow(state, options = {}) {            // [A V H] or_default: only undefined
  const { x, y, platform, rects, elements, strategy } = state;          // [H E] destructure() + get()s, in this order
  const { boundary = "clippingAncestors", rootBoundary = "viewport", elementContext = "floating", altBoundary = false, padding = 0 } =
    evaluate(options, state);                                           // [H E]
  const paddingObject = getPaddingObject(padding);
  const altContext = elementContext === "floating" ? "reference" : "floating";   // [V] is_str
  const element = elements[altBoundary ? altContext : elementContext];  // [V H] key_of: ToPropertyKey
  const clippingElement = (await platform.isElement?.(element)) ?? true // [A H L]
    ? element
    : element.contextElement || (await platform.getDocumentElement?.(elements.floating));   // [A H L]
  const clippingClientRect = rectToClientRect(
    await platform.getClippingRect({ element: clippingElement, boundary, rootBoundary, strategy }));  // [A H L]
  const floating = elementContext === "floating" ? rects.floating : null; // (the Rust reads rects.floating once)
  const rect = floating ? { x, y, width: floating.width, height: floating.height } : rects.reference;  // [H]
  const offsetParent = await platform.getOffsetParent?.(elements.floating);   // [A H L]
  const offsetScale = ((await platform.isElement?.(offsetParent)) && (await platform.getScale?.(offsetParent))) || { x: 1, y: 1 };  // [A H L]
  const elementClientRect = rectToClientRect(platform.convertOffsetParentRelativeRectToViewportRelativeRect
    ? await platform.convertOffsetParentRelativeRectToViewportRelativeRect({ elements, rect, offsetParent, strategy })   // [A H L]
    : rect);
  const c = clippingClientRect, e = elementClientRect, p = paddingObject;
  // (num(): ToNumber first, so `+` adds numbers even if a side were text)                         [V H]
  return {
    top: (c.top - e.top + +p.top) / offsetScale.y,
    bottom: (e.bottom - c.bottom + +p.bottom) / offsetScale.y,
    left: (c.left - e.left + +p.left) / offsetScale.x,
    right: (e.right - c.right + +p.right) / offsetScale.x,
  };
}

// ---- middleware/flip.rs
export const flip = (options = {}) => ({ name: "flip", options, fn: (state) => flipFn(state, options) });  // [V H A]

async function flipFn(state, options) {                                 // [A]
  const placement = text(state.placement), middlewareData = state.middlewareData, rects = state.rects,
    initialPlacement = text(state.initialPlacement), platform = state.platform, elements = state.elements;  // [H E]
  const { mainAxis: checkMainAxis = true, crossAxis: checkCrossAxis = true, fallbackPlacements: specifiedFallbackPlacements,
    fallbackStrategy = "bestFit", fallbackAxisSideDirection = "none", flipAlignment = true, ...detectOverflowOptions } =
    evaluate(options, state);                                           // [H E] destructure, get()s, rest()
  if (middlewareData.arrow?.alignmentOffset) return {};                 // [H V]
  const side = getSide(placement);                                      // [S]
  const initialSideAxis = getSideAxis(initialPlacement);
  const isBasePlacement = getSide(initialPlacement) === initialPlacement;   // [S]
  const rtl = await platform.isRTL?.(elements.floating);                // [A H L]
  const fallbackPlacements = specifiedFallbackPlacements
    ? Array.from(specifiedFallbackPlacements)                           // [H C] array_items: a copy
    : isBasePlacement || !flipAlignment ? [getOppositePlacement(initialPlacement)] : getExpandedPlacements(initialPlacement);  // [S C]
  const hasFallbackAxisSideDirection = fallbackAxisSideDirection !== "none";   // [V]
  if (!specifiedFallbackPlacements && hasFallbackAxisSideDirection) {
    fallbackPlacements.push(...getOppositeAxisPlacements(initialPlacement, !!flipAlignment,
      typeof fallbackAxisSideDirection === "string" ? fallbackAxisSideDirection : "", !!rtl));   // [S C V]
  }
  const placements = [initialPlacement, ...fallbackPlacements];         // [C]
  const overflow = await platform.detectOverflow(state, detectOverflowOptions);   // [A H L]
  const overflows = [];                                                 // [C]
  const overflowsData = Array.from(middlewareData.flip?.overflows || []);   // [H C]
  if (checkMainAxis) overflows.push(overflow[side]);
  if (checkCrossAxis) { const sides = getAlignmentSides(placement, rects, !!rtl); overflows.push(overflow[sides[0]], overflow[sides[1]]); }
  overflowsData.push({ placement, overflows: [...overflows] });         // [C H] js::array(overflows.clone())
  if (!overflows.every((side) => +side <= 0)) {                         // [V]
    const nextIndex = +(middlewareData.flip?.index || 0) + 1;           // [V H]
    const nextPlacement = Number.isInteger(nextIndex) && nextIndex >= 0 ? placements[nextIndex] : undefined;  // [H] at()
    if (nextPlacement) {
      const ignoreCrossAxisOverflow = checkCrossAxis === "alignment" ? initialSideAxis !== getSideAxis(text(nextPlacement)) : false;
      if (!ignoreCrossAxisOverflow ||
        overflowsData.every((d) => (getSideAxis(text(d.placement)) === initialSideAxis ? +d.overflows[0] > 0 : true))) {
        return { data: { index: nextIndex, overflows: overflowsData }, reset: { placement: nextPlacement } };
      }
    }
    let resetPlacement = overflowsData.filter((d) => +d.overflows[0] <= 0).sort((a, b) => a.overflows[1] - b.overflows[1])[0]?.placement;  // [H C]
    if (!resetPlacement) {
      if (fallbackStrategy === "bestFit") {
        const fits = [];
        for (const d of overflowsData) {
          if (hasFallbackAxisSideDirection) { const a = getSideAxis(text(d.placement)); if (a !== initialSideAxis && a !== "y") continue; }
          let total = 0;
          for (const o of Array.from(d.overflows)) { const n = +o; if (n > 0) total += n; }   // [V H]
          fits.push([d.placement, total]);
        }
        fits.sort((a, b) => a[1] - b[1]);                               // [H] support::sort is Array#sort
        if (fits.length && fits[0][0]) resetPlacement = fits[0][0];
      } else if (fallbackStrategy === "initialPlacement") resetPlacement = initialPlacement;
    }
    if (placement !== resetPlacement) return { reset: { placement: resetPlacement } };   // [V]
  }
  return {};
}

// ---- utils.rs (the ones flip uses that differ from the TypeScript's)
export function getOppositePlacement(placement) {                      // [S] format! + slice by side.len()
  const side = getSide(placement);
  return ({ left: "right", right: "left", bottom: "top", top: "bottom" }[side] ?? "undefined") + placement.slice(side.length);
}
export function getAlignmentSides(placement, rects, rtl) {             // [S] [String; 2] is a JS array of two
  const alignment = getAlignment(placement), alignmentAxis = getAlignmentAxis(placement), length = getAxisLength(alignmentAxis);
  let main = alignmentAxis === "x" ? (alignment === (rtl ? "end" : "start") ? "right" : "left") : alignment === "start" ? "bottom" : "top";
  if (+rects.reference[length] > +rects.floating[length]) main = getOppositePlacement(main);   // [H V E]
  return [main, getOppositePlacement(main)];
}

// ---- compute_position.rs
const MAX_RESET_COUNT = 50;
export async function computePosition(reference, floating, config) {   // [A] spawn_promise(compute(..))
  const { placement = "bottom", strategy = "absolute", middleware = [], platform } = config;   // [H E]
  const platformWithDetectOverflow = platform.detectOverflow ? platform : { ...platform, detectOverflow };   // [H]
  const rtl = await platform.isRTL?.(floating);                         // [A H L]
  const elementRects = () => platform.getElementRects({ reference, floating, strategy });   // [H L]
  let rects = await elementRects();
  let { x, y } = computeCoordsFromPlacement(rects, text(placement), rtl);   // [H S]
  let statefulPlacement = placement, resetCount = 0;
  const middlewareData = {};
  for (let i = 0; i < middleware.length; i++) {                         // [H] num(middleware, "length") each round
    const currentMiddleware = middleware[i];
    if (!currentMiddleware) continue;
    const { name, fn } = currentMiddleware;
    const elements = { reference, floating };
    const { x: nextX, y: nextY, data, reset } = await fn({ x, y, initialPlacement: placement, placement: statefulPlacement, strategy,
      middlewareData, rects, platform: platformWithDetectOverflow, elements });   // [A H L] call(fn, undefined, [state])
    x = nextX ?? x;
    y = nextY ?? y;
    middlewareData[name] = { ...middlewareData[name], ...data };        // [H] key_of, spread
    if (reset && resetCount < MAX_RESET_COUNT) {
      resetCount++;
      if (typeof reset === "object") {
        if (reset.placement) statefulPlacement = reset.placement;
        if (reset.rects) rects = reset.rects === true ? await elementRects() : reset.rects;
        ({ x, y } = computeCoordsFromPlacement(rects, text(statefulPlacement), rtl));
      }
      i = -1;
    }
  }
  return { x, y, placement: statefulPlacement, strategy, middlewareData };
}

// L, where the JS form is not the Rust's literal behaviour:
//  * `platform.m?.(arg)`: the Rust builds the arguments first (`call_method_opt(&p, "m", &[get(..)?])`), so a getter on
//    the argument runs before `p.m` is read, and even when `p.m` is missing; JS reads `p.m` first and skips the
//    arguments when it's missing.
//  * awaited() returns a non-object at once, with no microtask; `await` always takes one. spawn_promise starts the body
//    on port's event loop; an async function runs it at once, up to its first await.
//  * The TypeErrors' wording: support.rs writes its own ("is not a function", "Cannot destructure ..."), JS's engine
//    writes V8's.
// Each is what the TypeScript does: the Rust's literal behaviour there is an artefact of writing JS in Rust, not
// something the port means.
