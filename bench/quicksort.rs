fn partition(items: &mut [i32]) -> usize {
    let last = items.len() - 1;
    let pivot = items[last];
    let mut store = 0;
    for i in 0..last {
        if items[i] < pivot {
            items.swap(i, store);
            store += 1;
        }
    }
    items.swap(store, last);
    store
}

fn quicksort(items: &mut [i32]) {
    if items.len() <= 1 {
        return;
    }
    let p = partition(items);
    let (left, right) = items.split_at_mut(p);
    quicksort(left);
    quicksort(&mut right[1..]);
}

fn binary_search(items: &[i32], target: i32) -> Option<usize> {
    let mut lo = 0;
    let mut hi = items.len();
    while lo < hi {
        let mid = lo + (hi - lo) / 2;
        if items[mid] == target {
            return Some(mid);
        } else if items[mid] < target {
            lo = mid + 1;
        } else {
            hi = mid;
        }
    }
    None
}

fn main() { let mut x: u32 = 1; let mut v: Vec<i32> = Vec::new(); for _ in 0..2_000_000 { x = x.wrapping_mul(1664525).wrapping_add(1013904223); v.push((x >> 8) as i32); } quicksort(&mut v); println!("{} {}", v[0], v[1_000_000]); }
