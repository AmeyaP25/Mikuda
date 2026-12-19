// Shows target/site on this PC only: node site/serve.cjs, then http://localhost:8780
const http = require('http');
const fs = require('fs');
const path = require('path');

const root = path.join(__dirname, '..', 'target', 'site');
const types = { '.html': 'text/html; charset=utf-8', '.css': 'text/css', '.js': 'text/javascript', '.png': 'image/png', '.ico': 'image/x-icon', '.txt': 'text/plain; charset=utf-8' };

http.createServer((req, res) => {
  const name = decodeURIComponent(req.url.split('?')[0]);
  const full = path.join(root, path.normalize(name));
  const file = full.startsWith(root) && [full, full + '.html', path.join(full, 'index.html')].find((f) => fs.existsSync(f) && fs.statSync(f).isFile());
  res.writeHead(file ? 200 : 404, { 'Content-Type': types[path.extname(file || '.html')] || 'application/octet-stream', 'Cache-Control': 'no-store' });
  res.end(fs.readFileSync(file || path.join(root, '404.html')));
}).listen(8780, '127.0.0.1', () => console.log('http://localhost:8780'));
