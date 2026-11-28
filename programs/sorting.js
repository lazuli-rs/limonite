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

const items = [34, -7, 23, 32, 5, 62, 0, 99, -12, 8];
quicksort(items);
for (const x of items) console.log(String(x));
const i = binarySearch(items, 32);
console.log(i !== null ? `found at ${i}` : "missing");
console.log(String(binarySearch(items, 33) === null));
