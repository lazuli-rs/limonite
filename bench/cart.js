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

let s = 0; for (let i = 0; i < 600000; i++) { const cart = new Cart(); for (let k = 0; k < 8; k++) cart.apply({ type: "add", name: `item ${(i + k) % 5}`, price: k }); s = (s + cart.total()) >>> 0; } console.log(String(s));
