// Shows how many stars the GitHub repository has, in the header and the footer.
// One request to GitHub's public API, kept for an hour so a visitor asks rarely.
(function () {
  const places = document.querySelectorAll('.stars');
  if (!places.length) return;
  const show = (n) => {
    const text = n >= 1000 ? (n / 1000).toFixed(n >= 10000 ? 0 : 1).replace(/\.0$/, '') + 'k' : String(n);
    for (const place of places) { place.textContent = text; place.hidden = false; }
  };
  const KEY = 'mikuda-stars';
  try {
    const saved = JSON.parse(localStorage.getItem(KEY) || 'null');
    if (saved && typeof saved.n === 'number') {
      show(saved.n);
      if (Date.now() - saved.t < 3600e3) return;
    }
  } catch (_) {}
  fetch('https://api.github.com/repos/ferdousmikdad/Mikuda', { headers: { Accept: 'application/vnd.github+json' } })
    .then((r) => (r.ok ? r.json() : Promise.reject()))
    .then((repo) => {
      if (typeof repo.stargazers_count !== 'number') return;
      show(repo.stargazers_count);
      try { localStorage.setItem(KEY, JSON.stringify({ n: repo.stargazers_count, t: Date.now() })); } catch (_) {}
    })
    .catch(() => {});
})();
