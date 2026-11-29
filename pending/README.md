# Programs for work in progress

`node harness/run.mjs pending/` runs them; the default harness run leaves them out.

* `pending/*.rs`: programs a change in progress is to make agree with their native build. Each moves to `tests/`
  when it does. Today: `addr_stored.rs`, the case docs/ADDRESSES.md leaves (references stored in memory).
* `pending/loud/*.rs`: programs the JS must stop on, with the error their first line names (`// loud: <text>`),
  however they run natively: what a design leaves refused on purpose. None today (docs/REFERENCES.md's, through
  function pointers and `dyn` methods, get their answers since docs/ADDRESSES.md step 5, and moved to `tests/`).
