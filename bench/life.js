class World {
  constructor(rows) {
    this.width = rows[0].length;
    this.height = rows.length;
    this.cells = rows.flatMap((row) => [...row].map((c) => c === "#"));
  }

  neighbors(x, y) {
    let n = 0;
    for (const dy of [this.height - 1, 0, 1]) {
      for (const dx of [this.width - 1, 0, 1]) {
        if (dx === 0 && dy === 0) continue;
        const nx = (x + dx) % this.width;
        const ny = (y + dy) % this.height;
        if (this.cells[ny * this.width + nx]) n++;
      }
    }
    return n;
  }

  step() {
    const next = this.cells.slice();
    for (let y = 0; y < this.height; y++) {
      for (let x = 0; x < this.width; x++) {
        const i = y * this.width + x;
        const n = this.neighbors(x, y);
        next[i] = n === 3 || (this.cells[i] && n === 2);
      }
    }
    this.cells = next;
  }

  print() {
    for (let y = 0; y < this.height; y++) {
      const row = this.cells.slice(y * this.width, (y + 1) * this.width);
      console.log(row.map((c) => (c ? "#" : ".")).join(""));
    }
  }
}

const rows = Array.from({ length: 64 }, (_, y) => Array.from({ length: 64 }, (_, x) => ((x * 7 + y * 13) % 5 === 0 ? "#" : ".")).join("")); const w = new World(rows); for (let i = 0; i < 600; i++) w.step(); console.log(String(w.cells.filter((c) => c).length));
