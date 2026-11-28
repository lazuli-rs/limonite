function partition(items, lo, hi) {
  const pivot = items[hi];
  let store = lo;
  for (let i = lo; i < hi; i++) {
    if (items[i] < pivot) {
      [items[i], items[store]] = [items[store], items[i]];
      store++;
    }
  }
  [items[store], items[hi]] = [items[hi], items[store]];
  return store;
}

function quicksort(items, lo = 0, hi = items.length - 1) {
  if (lo >= hi) return;
  const p = partition(items, lo, hi);
  quicksort(items, lo, p - 1);
  quicksort(items, p + 1, hi);
}

function binarySearch(items, target) {
  let lo = 0;
  let hi = items.length;
  while (lo < hi) {
    const mid = lo + Math.floor((hi - lo) / 2);
    if (items[mid] === target) return mid;
    if (items[mid] < target) lo = mid + 1;
    else hi = mid;
  }
  return null;
}

let x = 1; const v = []; for (let i = 0; i < 2000000; i++) { x = (Math.imul(x, 1664525) + 1013904223) >>> 0; v.push(x >>> 8); } quicksort(v); console.log(`${v[0]} ${v[1000000]}`);
