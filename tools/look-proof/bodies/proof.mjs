// Souls' characters and an uploaded body, before and after #10667: pictures from 1.5 m and 6 m, what the page keeps decoded, a lost card, a
// view that comes again. No server and no world: the browser's requests are answered from files.
//   node tools/look-proof/bodies/proof.mjs --out <folder> [--from <checkout with the media>]
import { mkdirSync, readFileSync, writeFileSync } from 'node:fs'; import { createRequire } from 'node:module'; import { join, resolve } from 'node:path'; import { pathToFileURL } from 'node:url'; import { parseArgs } from 'node:util';
import { browsersPath, launchArgs, resolvePlaywright } from '../../playtest/lib/platform.mjs';
const { values: o } = parseArgs({ options: { out: { type: 'string' }, from: { type: 'string', default: '.' } } }), out = resolve(o.out), root = join(import.meta.dirname, '../../..'), web = join(root, 'apps/web'), media = resolve(o.from), page = join(out, 'page'), sleep = (ms) => new Promise((r) => setTimeout(r, ms)); mkdirSync(out, { recursive: true });
const need = createRequire(join(web, 'package.json')), { build } = await import(pathToFileURL(need.resolve('vite')).href), draco = join(need.resolve('three'), '../../examples/jsm/libs/draco/gltf');
await build({ configFile: false, root: web, publicDir: false, logLevel: 'warn', resolve: { dedupe: ['three'] }, build: { outDir: page, emptyOutDir: true, target: 'esnext', modulePreload: false, rollupOptions: { input: join(import.meta.dirname, 'bodies.ts'), output: { entryFileNames: 'bodies.js', chunkFileNames: '[name].js' } } } });
const characters = join(media, 'worlds/littlemartians/characters'), read = (f) => { const b = readFileSync(f), n = b.readUInt32LE(12); return { json: JSON.parse(b.subarray(20, 20 + n)), bin: b.subarray(28 + n) }; };
browsersPath(); const browser = await resolvePlaywright().chromium.launch({ args: launchArgs().args });
/** An uploaded body as the rules allow it (two pictures, at most 1024 a side): the public rig, wearing a character's colour and direction. */
async function uploaded() {
  const scan = read(join(characters, 'verdelis.glb')), m = scan.json.materials[0], p = await browser.newPage(), pics = [];
  for (const t of [m.pbrMetallicRoughness.baseColorTexture, m.normalTexture]) { const x = scan.json.textures[t.index], v = scan.json.bufferViews[scan.json.images[x.extensions?.EXT_texture_webp?.source ?? x.source].bufferView], from = v.byteOffset ?? 0;
    pics.push(Buffer.from(await p.evaluate(async (b64) => { const im = await createImageBitmap(await (await fetch('data:image/webp;base64,' + b64)).blob(), { resizeWidth: 1024, resizeHeight: 1024, resizeQuality: 'high' }), c = new OffscreenCanvas(1024, 1024); c.getContext('2d').drawImage(im, 0, 0); const b = new Uint8Array(await (await c.convertToBlob({ type: 'image/png' })).arrayBuffer()); let s = ''; for (let i = 0; i < b.length; i += 9000) s += String.fromCharCode(...b.subarray(i, i + 9000)); return btoa(s); }, scan.bin.subarray(from, from + v.byteLength).toString('base64')), 'base64')); }
  await p.close();
  const { json, bin } = read(join(media, 'mars/viewer/public/modular/environment/animated-casual.glb')), parts = [Buffer.from(bin)]; let at = bin.length;
  json.images = []; json.textures = []; json.bufferViews ??= [];
  for (const pic of pics) { const pad = Buffer.alloc((4 - at % 4) % 4); parts.push(pad); at += pad.length; json.bufferViews.push({ buffer: 0, byteOffset: at, byteLength: pic.length }); json.images.push({ mimeType: 'image/png', bufferView: json.bufferViews.length - 1 }); json.textures.push({ source: json.images.length - 1 }); parts.push(pic); at += pic.length; }
  for (const x of json.materials) { x.pbrMetallicRoughness = { ...x.pbrMetallicRoughness, baseColorTexture: { index: 0 }, baseColorFactor: [1, 1, 1, 1] }; x.normalTexture = { index: 1 }; }
  const tail = Buffer.alloc((4 - at % 4) % 4); parts.push(tail); at += tail.length; json.buffers[0].byteLength = at; let j = Buffer.from(JSON.stringify(json)); j = Buffer.concat([j, Buffer.alloc((4 - j.length % 4) % 4, 32)]);
  const h = Buffer.alloc(20), c = Buffer.alloc(8); h.writeUInt32LE(0x46546c67, 0); h.writeUInt32LE(2, 4); h.writeUInt32LE(28 + j.length + at, 8); h.writeUInt32LE(j.length, 12); h.writeUInt32LE(0x4e4f534a, 16); c.writeUInt32LE(at, 0); c.writeUInt32LE(0x004e4942, 4);
  return Buffer.concat([h, j, c, ...parts]);
}
const body = await uploaded(), said = {}, errors = [], TYPES = { js: 'text/javascript', wasm: 'application/wasm', glb: 'model/gltf-binary' };
const keep = (name, url) => writeFileSync(join(out, name + '.png'), Buffer.from(url.split(',')[1], 'base64'));
for (const arm of ['today', 'new', 'large']) {
  const ctx = await browser.newContext({ viewport: { width: 1600, height: 1000 } }); await ctx.route('https://bodies.test/**', (r) => { const p = new URL(r.request().url()).pathname; try {
    if (p === '/') return r.fulfill({ contentType: 'text/html', body: '<!doctype html><style>body{margin:0}</style><script type="module" src="/bodies.js"></script>' });
    const b = p.includes('/v1/edge/body/') ? body : readFileSync(p.startsWith('/draco/') ? join(draco, p.slice(7)) : p.startsWith('/characters/') ? join(characters, p.slice(12)) : join(page, p)); return r.fulfill({ contentType: TYPES[p.split('.').pop()] ?? 'application/octet-stream', body: b }); } catch { console.log('no file', p); return r.fulfill({ status: 404, body: '' }); } });
  const p = await ctx.newPage(); console.log(arm); p.on('pageerror', (e) => { errors.push(arm + ' ' + e); console.log(errors.at(-1)); }); p.setDefaultTimeout(120_000); p.on('console', (m) => { if (['error', 'warning'].includes(m.type())) { errors.push(arm + ' ' + m.text().slice(0, 200)); console.log(errors.at(-1)); } });
  await p.addInitScript(() => { const real = createImageBitmap, n = (window.__came = { pictures: 0, MB: 0 }); window.createImageBitmap = async (...a) => { const b = await real(...a); n.pictures++; n.MB += b.width * b.height * 4 / 1e6; return b; }; });
  await p.goto('https://bodies.test/?arm=' + arm); await p.evaluate(() => window.__bodies.ready); const who = await p.evaluate(() => window.__bodies.who), shot = async (i, far, tag) => keep(`${who[i]}-${far}m-${tag}`, await p.evaluate(([i, far]) => window.__bodies.shot(i, far), [i, far]));
  const s = (said[arm] = { decodedInPage: await p.evaluate(() => window.__came), first: await p.evaluate(() => window.__bodies.weights()) });
  for (let i = 0; i < who.length; i++) for (const far of [1.5, 6]) await shot(i, far, arm);
  await sleep(5000); s.later = await p.evaluate(() => window.__bodies.weights()); await shot(2, 1.5, arm + '-again');
  if (arm !== 'large') {
    await p.evaluate(() => window.__bodies.lose()); await sleep(6000); for (const i of [0, 2, 6]) { await shot(i, 1.5, arm + '-after-lost'); s['shown' + i] = await p.evaluate(() => window.__bodies.until()); await sleep(1500); await shot(i, 1.5, arm + '-after-lost-later'); } s.afterLost = await p.evaluate(() => window.__bodies.weights());
    keep(`${who[2]}-1.5m-${arm}-remount`, await p.evaluate(() => window.__bodies.remount(2, 1.5))); await sleep(5000); s.afterRemount = await p.evaluate(() => window.__bodies.weights());
  }
  console.log(arm, JSON.stringify(s)); writeFileSync(join(out, 'said.json'), JSON.stringify({ said, errors }, null, 1)); await ctx.close();
}
console.log('errors', errors.slice(0, 20)); await browser.close(); process.exit();
