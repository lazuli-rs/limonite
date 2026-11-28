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

let root = null, x = 1, d = 0; for (let i = 0; i < 400000; i++) { x = (Math.imul(x, 1664525) + 1013904223) >>> 0; const k = x >>> 8; if (root === null) root = new Node(k); else if (!insert(root, k)) d++; } let hits = 0; for (let k = 0; k < 400000; k++) if (contains(root, k * 37)) hits++; let sum = 0; walk(root, (k) => { sum = (sum + k) >>> 0; }); console.log(`${d} ${hits} ${depth(root)} ${sum}`);
