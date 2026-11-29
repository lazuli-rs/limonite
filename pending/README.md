# Programs for work in progress

`node harness/run.mjs pending/` runs them; the default harness run leaves them out.

* `pending/*.rs`: programs a change in progress is to make agree with their native build. Each moves to `tests/`
  when it does. Today: docs/REFERENCES.md's targets (`refaddr_*`), which fail loudly until its steps 3 and 4.
* `pending/loud/*.rs`: programs the JS must stop on, with the error their first line names (`// loud: <text>`),
  however they run natively: what docs/REFERENCES.md leaves refused on purpose (references through function
  pointers and `dyn` methods). They pass today and must keep passing.
