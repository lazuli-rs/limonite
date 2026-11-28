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

fn main() {
    let mut items = vec![34, -7, 23, 32, 5, 62, 0, 99, -12, 8];
    quicksort(&mut items);
    for x in &items {
        println!("{x}");
    }
    match binary_search(&items, 32) {
        Some(i) => println!("found at {i}"),
        None => println!("missing"),
    }
    println!("{}", binary_search(&items, 33).is_none());
}
