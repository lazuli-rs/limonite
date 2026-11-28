class List {
  head = null;
  len = 0;

  pushFront(value) {
    this.head = { value, next: this.head };
    this.len++;
  }

  pushBack(value) {
    const node = { value, next: null };
    if (this.head === null) {
      this.head = node;
    } else {
      let cur = this.head;
      while (cur.next !== null) cur = cur.next;
      cur.next = node;
    }
    this.len++;
  }

  popFront() {
    const node = this.head;
    if (node === null) return null;
    this.head = node.next;
    this.len--;
    return node.value;
  }

  reverse() {
    let prev = null;
    let cur = this.head;
    while (cur !== null) {
      const next = cur.next;
      cur.next = prev;
      prev = cur;
      cur = next;
    }
    this.head = prev;
  }

  sum() {
    let total = 0;
    for (let cur = this.head; cur !== null; cur = cur.next) total += cur.value;
    return total;
  }
}

const list = new List();
for (let i = 1; i <= 5; i++) list.pushBack(i * 10);
list.pushFront(5);
list.reverse();
console.log(`${list.len} ${list.sum()}`);
let v;
while ((v = list.popFront()) !== null) console.log(String(v));
console.log(String(list.len));
