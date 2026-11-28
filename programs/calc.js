class Parser {
  constructor(src) {
    this.src = src;
    this.pos = 0;
  }

  peek() {
    return this.src[this.pos];
  }

  skipSpaces() {
    while (this.peek() === " ") this.pos++;
  }

  eat(options) {
    this.skipSpaces();
    const c = this.peek();
    if (c === undefined || !options.includes(c)) return null;
    this.pos++;
    return c;
  }

  expr() {
    let left = this.term();
    let op;
    while ((op = this.eat("+-")) !== null) left = { type: "bin", left, op, right: this.term() };
    return left;
  }

  term() {
    let left = this.factor();
    let op;
    while ((op = this.eat("*/")) !== null) left = { type: "bin", left, op, right: this.factor() };
    return left;
  }

  factor() {
    if (this.eat("-") !== null) return { type: "neg", inner: this.factor() };
    if (this.eat("(") !== null) {
      const inner = this.expr();
      if (this.eat(")") === null) throw new Error("expected )");
      return inner;
    }
    return this.number();
  }

  number() {
    this.skipSpaces();
    let value = 0;
    let seen = false;
    while (this.peek() >= "0" && this.peek() <= "9") {
      value = value * 10 + Number(this.peek());
      seen = true;
      this.pos++;
    }
    if (seen) return { type: "num", value };
    throw new Error(this.peek() !== undefined ? `unexpected ${this.peek()}` : "unexpected end");
  }
}

function evaluate(e) {
  switch (e.type) {
    case "num":
      return e.value;
    case "neg":
      return -evaluate(e.inner);
    case "bin": {
      const l = evaluate(e.left);
      const r = evaluate(e.right);
      switch (e.op) {
        case "+":
          return l + r;
        case "-":
          return l - r;
        case "*":
          return l * r;
        case "/":
          if (r === 0) throw new Error("division by zero");
          return l / r;
      }
    }
  }
}

function run(src) {
  const p = new Parser(src);
  const e = p.expr();
  p.skipSpaces();
  if (p.peek() !== undefined) throw new Error(`unexpected ${p.peek()}`);
  return evaluate(e);
}

for (const src of ["1 + 2 * 3", "(1+2)*3 - -4", "10 / 4", "8 / (3 - 3)", "2 * (3 + ", "7 & 2", ""]) {
  try {
    console.log(`${src} = ${run(src)}`);
  } catch (e) {
    console.log(`${src} -> ${e.message}`);
  }
}
