F="--enable-bulk-memory --enable-reference-types --enable-multivalue --enable-mutable-globals --enable-nontrapping-float-to-int --enable-sign-ext --enable-bulk-memory-opt --enable-call-indirect-overlong"
for p in leptos1 leptos50 dioxus1 dioxus50; do js/node_modules/.bin/wasm-opt -Oz $F out/$p/app_bg.wasm -o out/$p/o.wasm 2>&1 | tail -2; done
