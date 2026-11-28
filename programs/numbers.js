function gcd(a, b) {
  while (b !== 0) [a, b] = [b, a % b];
  return a;
}

function fib(n) {
  return n < 2 ? n : fib(n - 1) + fib(n - 2);
}

function sieve(limit) {
  const composite = new Array(limit + 1).fill(false);
  const primes = [];
  for (let i = 2; i <= limit; i++) {
    if (composite[i]) continue;
    primes.push(i);
    for (let j = i * i; j <= limit; j += i) composite[j] = true;
  }
  return primes;
}

function collatz(n) {
  let steps = 0;
  while (n !== 1) {
    n = n % 2 === 0 ? n / 2 : 3 * n + 1;
    steps++;
  }
  return steps;
}

console.log(String(gcd(1071, 462)));
console.log(String(fib(20)));
const primes = sieve(100);
console.log(`${primes.length} ${primes[primes.length - 1]}`);
console.log(String(collatz(27)));
