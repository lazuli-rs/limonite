function count(text) {
  const counts = new Map();
  for (const raw of text.split(/\s+/)) {
    const word = raw.replace(/^[^a-z0-9]+|[^a-z0-9]+$/gi, "").toLowerCase();
    if (word) counts.set(word, (counts.get(word) ?? 0) + 1);
  }
  return counts;
}

const text = "The quick brown fox. The lazy dog! The end, quick -- the fox ran. ".repeat(2000); let n = 0; for (let i = 0; i < 5; i++) n += count(text).size; console.log(String(n));
