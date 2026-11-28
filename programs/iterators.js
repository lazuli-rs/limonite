const makeCounter = (start) => {
  let n = start;
  return () => ++n;
};

const compose = (f, g) => (x) => g(f(x));

function average(students, year) {
  const scores = students.filter((s) => s.year === year).map((s) => s.score);
  if (scores.length === 0) return null;
  return scores.reduce((a, b) => a + b, 0) / scores.length;
}

const students = [
  { id: 1, score: 90, year: 1 },
  { id: 2, score: 72, year: 2 },
  { id: 3, score: 85, year: 1 },
  { id: 4, score: 64, year: 2 },
  { id: 5, score: 99, year: 3 },
];
for (let year = 1; year <= 4; year++) {
  const avg = average(students, year);
  console.log(`year ${year}: ${avg ?? "none"}`);
}
const best = students.reduce((a, b) => (b.score >= a.score ? b : a));
console.log(`best ${best.id}`);
let evens = 0;
for (let n = 1; n <= 10; n++) if (n % 2 === 0) evens += n * n;
console.log(String(evens));
const next = makeCounter(5);
console.log(`${next()} ${next()} ${next()}`);
const f = compose((x) => x + 1, (x) => x * 10);
console.log(String(f(4)));
const pairs = [..."abc"].map((c, i) => [i, c]);
for (const [i, c] of pairs.reverse()) console.log(`${i}${c}`);
console.log(String(students.some((s) => s.score > 95) && students.every((s) => s.score > 60)));
