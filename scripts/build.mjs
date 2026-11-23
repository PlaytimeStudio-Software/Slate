import { mkdir, readdir, readFile, writeFile } from 'node:fs/promises';
import { resolve } from 'node:path';

const dist = resolve('dist');
const contentTypes = {
  html: 'text/html;charset=UTF-8',
  css: 'text/css;charset=UTF-8',
  js: 'text/javascript;charset=UTF-8',
  mjs: 'text/javascript;charset=UTF-8',
  txt: 'text/plain;charset=UTF-8',
  json: 'application/json',
  wasm: 'application/wasm',
  bcmap: 'application/octet-stream',
  pfb: 'application/octet-stream',
  ttf: 'font/ttf',
  woff2: 'font/woff2'
};

async function assetFiles(directory, root = false) {
  const entries = await readdir(directory, { withFileTypes: true });
  const files = [];
  for (const entry of entries) {
    if (root && ['server', '.openai'].includes(entry.name)) continue;
    const path = resolve(directory, entry.name);
    if (entry.isDirectory()) files.push(...await assetFiles(path));
    else files.push(path);
  }
  return files.sort();
}

const assets = {};
for (const file of await assetFiles(dist, true)) {
  const url = '/' + file.slice(dist.length + 1).replaceAll('\\', '/');
  const extension = url.split('.').at(-1);
  const contentType = contentTypes[extension] ?? 'application/octet-stream';
  assets[url] = [contentType, (await readFile(file)).toString('base64')];
}
for (const required of ['index.html', 'app.js', 'production.js', 'story.js', 'formats.js', 'tools.js', 'collaboration.js']) {
  if (!assets['/' + required]) throw new Error('Missing asset ' + required);
}

const worker = await readFile('worker/index.js', 'utf8');
await mkdir('dist/server', { recursive: true });
await writeFile('dist/server/index.js', 'const assets = ' + JSON.stringify(assets) + ';\n' + worker);
console.log('Packaged ' + Object.keys(assets).length + ' assets.');
