class Node {
  constructor(key) {
    this.key = key;
    this.left = null;
    this.right = null;
  }
}

function insert(node, key) {
  if (key === node.key) return false;
  const side = key < node.key ? "left" : "right";
  if (node[side] === null) {
    node[side] = new Node(key);
    return true;
  }
  return insert(node[side], key);
}

function contains(node, key) {
  while (node !== null) {
    if (key === node.key) return true;
    node = key < node.key ? node.left : node.right;
  }
  return false;
}

function depth(node) {
  return node === null ? 0 : 1 + Math.max(depth(node.left), depth(node.right));
}

function walk(node, visit) {
  if (node === null) return;
  walk(node.left, visit);
  visit(node.key);
  walk(node.right, visit);
}

let root = null;
for (const k of [50, 30, 70, 20, 40, 60, 80, 30, 65]) {
  if (root === null) root = new Node(k);
  else if (!insert(root, k)) console.log(`duplicate ${k}`);
}
console.log(`${contains(root, 65)} ${contains(root, 66)} ${depth(root)}`);
let sum = 0;
const sorted = [];
walk(root, (k) => {
  sum += k;
  sorted.push(k);
});
console.log(String(sum));
for (const k of sorted) console.log(String(k));
