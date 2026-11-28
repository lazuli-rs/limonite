function count(text) {
  const counts = new Map();
  for (const raw of text.split(/\s+/)) {
    const word = raw.replace(/^[^a-z0-9]+|[^a-z0-9]+$/gi, "").toLowerCase();
    if (word) counts.set(word, (counts.get(word) ?? 0) + 1);
  }
  return counts;
}

const text = "The quick brown fox. The lazy dog! The end, quick -- the fox ran.";
const counts = [...count(text)].sort((a, b) => b[1] - a[1] || (a[0] < b[0] ? -1 : 1));
for (const [word, n] of counts.slice(0, 4)) console.log(`${word}: ${n}`);
console.log(String(counts.length));
