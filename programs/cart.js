class Cart {
  items = [];

  find(name) {
    return this.items.find((i) => i.name === name) ?? null;
  }

  apply(action) {
    switch (action.type) {
      case "add": {
        const item = this.find(action.name);
        if (item) item.qty += 1;
        else this.items.push({ name: action.name, price: action.price, qty: 1 });
        return;
      }
      case "remove": {
        const before = this.items.length;
        this.items = this.items.filter((i) => i.name !== action.name);
        if (this.items.length === before) throw new Error(`no such item: ${action.name}`);
        return;
      }
      case "setQty": {
        const item = this.find(action.name);
        if (!item) throw new Error(`no such item: ${action.name}`);
        item.qty = action.qty;
        return;
      }
      case "clear":
        this.items = [];
        return;
    }
  }

  total() {
    return this.items.reduce((sum, i) => sum + i.price * i.qty, 0);
  }
}

const cart = new Cart();
const actions = [
  { type: "add", name: "tea", price: 450 },
  { type: "add", name: "cake", price: 700 },
  { type: "add", name: "tea", price: 450 },
  { type: "setQty", name: "cake", qty: 3 },
  { type: "remove", name: "pie" },
  { type: "remove", name: "cake" },
  { type: "clear" },
];
for (const action of actions) {
  try {
    cart.apply(action);
  } catch (e) {
    console.log(`error: ${e.message}`);
  }
  console.log(`${cart.items.length} items, total ${cart.total()}`);
}
