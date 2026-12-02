// lazuli-signals' core.rs `setSignal`, lowered by hand to what a compiler would write knowing what the Rust's types
// are on the web. Tags: what the lowering had to know.
//   T  a port::thread_local! in a single-threaded module is a module variable; one with a pure initializer is made
//      at load, not checked on each access (globalQueue(), isEqualFn())
//   F  port::Func<dyn Fn> is a JS function: calling it is a call, `same` is `===`
//   V  port::Value is the JS value: clone() is nothing, strict_eq is `===`
//   U  an enum whose variants' payloads are told apart by their JS class needs no wrapper (WriteSubject::Node(el) is
//      el); WriteArg needs its tag once a Value can itself be a JS function
//   E  `?` on Result<_, Thrown> is a JS exception passing through
// Callees stay calls (Limonite inlined stashFlushed, captureWriteSnapshot and notePromotedWrite into its setSignal).
function setSignal(el, v) {
  if (writeHook !== null) writeHook(el);                                           // [T F U E]
  // (dev: the owned-scope check, compiled out without the feature)
  const currentValue = el._pendingValue !== null ? el._pendingValue : el._value;   // [V] Option<Value>: None is null
  if (v instanceof Update) v = v.f(currentValue);                                  // [U F E]
  if (laneWriteHook !== null && el._config & CONFIG_OVERRIDE) return laneWriteHook(el, v);   // [T F E]
  if (el._config & CONFIG_HELD) joinFuture(txOf(el));
  const custom = observeFlightHook !== null ? !(el._equals !== null && el._equals === isEqualFn) : null;   // [T F]
  const valueChanged = (el._statusFlags & STATUS_UNINITIALIZED) !== 0 || (el._x !== null && el._x._shownError !== null) ||
    (custom === false ? currentValue !== v : !isSame(el, currentValue, v));        // [V E]
  if (!valueChanged) return v;
  if (snapshotCaptureActive) captureWriteSnapshot(el, currentValue);               // [T V]
  const wasStaged = el._pendingValue !== null;
  if (!wasStaged) queuePendingNode(el);
  else if (el._config & CONFIG_HELD && !globalQueue._running) stashFlushed(el);    // [T]
  const nets = custom === true && wasStaged && !((el._statusFlags & STATUS_UNINITIALIZED) !== 0 || (el._x !== null && el._x._shownError !== null)) &&
    isSame(el, el._value, v);                                                      // [V E]
  el._pendingValue = nets ? el._value : v;
  if (context !== null) notePromotedWrite(el);                                     // [T]
  if (el._fn !== null) el._time = clock;                                           // [T] is_computed()
  if (wasStaged && el._notifiedAt === (notifyEpoch | 0)) return v;                 // [T] u32 as i32
  insertSubs(el);
  schedule();
  return v;
}
