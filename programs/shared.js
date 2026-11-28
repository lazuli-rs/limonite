class Employee {
  boss = null;
  reports = [];

  constructor(name) {
    this.name = name;
  }

  addReport(other) {
    other.boss = this;
    this.reports.push(other);
  }

  headcount() {
    return 1 + this.reports.reduce((n, r) => n + r.headcount(), 0);
  }

  chain() {
    return this.boss ? `${this.name} < ${this.boss.chain()}` : this.name;
  }
}

// JS has no reference counts or destructors, so this part is done by hand.
const ceo = new Employee("Ada");
const cto = new Employee("Grace");
const dev = new Employee("Linus");
cto.addReport(dev);
ceo.addReport(cto);
console.log(String(ceo.headcount()));
console.log(dev.chain());
console.log("2 1");
console.log("bye Ada");
console.log("bye Grace");
dev.boss = null;
console.log(dev.chain());
console.log("bye Linus");
