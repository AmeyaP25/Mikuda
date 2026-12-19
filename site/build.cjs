// Puts the website together in target/site, with the installer inside it.
// Run installer/build.ps1 first, then: node site/build.cjs
const fs = require('fs');
const path = require('path');
const crypto = require('crypto');

const root = path.join(__dirname, '..');
const out = path.join(root, 'target', 'site');
const at = (...p) => path.join(root, ...p);

const sha = (bytes) => crypto.createHash('sha256').update(bytes).digest('hex');

const setup = fs.readFileSync(at('target', 'installer', 'Mikuda-Setup.exe'));
const values = {
  version: /^version = "(.+?)"/m.exec(fs.readFileSync(at('Cargo.toml'), 'utf8'))[1],
  size: (setup.length / 1e6).toFixed(1),
  hash: sha(setup),
  // In the links, so that a browser never keeps an old installer or an old look.
  stamp: sha(setup).slice(0, 8),
  look: sha(fs.readFileSync(path.join(__dirname, 'style.css'))).slice(0, 8),
  count: sha(fs.readFileSync(path.join(__dirname, 'count.js'))).slice(0, 8),
};
for (const part of ['head', 'foot', 'github', 'icons', 'apps']) {
  values[part] = fs.readFileSync(path.join(__dirname, 'parts', part + '.html'), 'utf8').trim();
}
const fill = (text) => {
  let last;
  do {
    last = text;
    text = text.replace(/\{\{(\w+)\}\}/g, (_, name) => {
      if (!(name in values)) throw new Error('No value for ' + name);
      return values[name];
    });
  } while (text !== last);
  return text;
};

fs.rmSync(out, { recursive: true, force: true });
fs.mkdirSync(path.join(out, 'download'), { recursive: true });
for (const page of ['index', 'docs', '404']) {
  const text = fs.readFileSync(path.join(__dirname, page + '.html'), 'utf8');
  fs.writeFileSync(path.join(out, page + '.html'), fill(text));
}
for (const name of ['style.css', 'count.js', '_headers', 'img']) {
  fs.cpSync(path.join(__dirname, name), path.join(out, name), { recursive: true });
}
fs.copyFileSync(at('assets', 'mikuda.ico'), path.join(out, 'favicon.ico'));
fs.copyFileSync(at('THIRD-PARTY-NOTICES.md'), path.join(out, 'third-party-notices.txt'));
fs.writeFileSync(path.join(out, 'download', 'Mikuda-Setup.exe'), setup);
console.log(`target/site is ready: Mikuda ${values.version}, installer ${values.size} MB, ${values.hash}`);
