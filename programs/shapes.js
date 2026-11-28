class Shape {
  describe() {
    return `${this.name()} with area ${this.area().toFixed(2)}`;
  }
}

class Circle extends Shape {
  constructor(r) {
    super();
    this.r = r;
  }
  area() {
    return Math.PI * this.r * this.r;
  }
  name() {
    return "circle";
  }
  scale(by) {
    this.r *= by;
  }
}

class Rect extends Shape {
  constructor(w, h) {
    super();
    this.w = w;
    this.h = h;
  }
  area() {
    return this.w * this.h;
  }
  name() {
    return this.w === this.h ? "square" : "rect";
  }
  scale(by) {
    this.w *= by;
    this.h *= by;
  }
}

const shapes = [new Circle(1.5), new Rect(2, 3), new Rect(4, 4)];
for (const s of shapes) console.log(s.describe());
for (const s of shapes) s.scale(2);
const total = shapes.reduce((sum, s) => sum + s.area(), 0);
console.log(total.toFixed(3));
