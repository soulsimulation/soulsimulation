// node --test tools/world-launcher/things.test.mjs (#10216: a world's things as JSON, and a named place as one GLB)
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { createServer } from 'node:http';
import { copyFileSync, mkdirSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { joinGlbs, readGlb, writeGlb } from './glb-join.mjs';
import { openLauncher } from './launcher.mjs';
import { addresses, inside, licenceIn, partsOf, slugOf, thingsJson, thingsOf } from './things.mjs';
import { testPort } from '../lib/test-port.ts';

function enc(v) {
  const out = [];
  const head = (major, n) => { if (n < 24) out.push((major << 5) | n); else if (n < 256) out.push((major << 5) | 24, n); else if (n < 65536) out.push((major << 5) | 25, n >> 8, n & 255); else { out.push((major << 5) | 26); for (const s of [24, 16, 8, 0]) out.push((n >>> s) & 255); } };
  const item = (x) => {
    if (x === null) out.push(0xf6);
    else if (typeof x === 'number') x >= 0 ? head(0, x) : head(1, -1 - x);
    else if (x instanceof Uint8Array) { head(2, x.length); for (const b of x) out.push(b); }
    else if (typeof x === 'string') { const b = new TextEncoder().encode(x); head(3, b.length); for (const c of b) out.push(c); }
    else if (Array.isArray(x)) { head(4, x.length); x.forEach(item); }
    else { head(5, x.size); for (const [k, y] of x) { item(k); item(y); } }
  };
  item(v);
  return Uint8Array.from(out);
}
const { cbor } = await import('./soul-names.mjs');

/** A model of one triangle, with a picture: its first corner `x` metres along. */
function model(x, { extra = {} } = {}) {
  const at = new Float32Array([x, 0, 0, x + 1, 0, 0, x, 1, 0]), pic = Buffer.from([1, 2, 3, 4]);
  return writeGlb({ asset: { version: '2.0' }, scene: 0, scenes: [{ nodes: [0] }], nodes: [{ name: 'root', children: [1] }, { mesh: 0 }], buffers: [{ byteLength: 40 }],
    bufferViews: [{ buffer: 0, byteLength: 36 }, { buffer: 0, byteOffset: 36, byteLength: 4 }], accessors: [{ bufferView: 0, componentType: 5126, count: 3, type: 'VEC3', min: [x, 0, 0], max: [x + 1, 1, 0] }],
    images: [{ bufferView: 1, mimeType: 'image/png' }], textures: [{ source: 0 }], materials: [{ pbrMetallicRoughness: { baseColorTexture: { index: 0 } } }],
    meshes: [{ primitives: [{ attributes: { POSITION: 0 }, material: 0 }] }], ...extra }, Buffer.concat([Buffer.from(at.buffer), pic]));
}

const A = `1220${'aa'.repeat(32)}`, B = `1220${'bb'.repeat(32)}`, C = `1220${'cc'.repeat(32)}`;
const scope = new Uint8Array(16).fill(0x11), id = (n) => [scope, n], Q = 2 ** 30, H = Math.round(Q * Math.SQRT1_2), utf8 = new TextEncoder();
const rec = (n, kind, { up = 1, slot, fields = [], pos = [0, 0, 0], rot = [Q, 0, 0, 0] } = {}) => new Map([[1, id(n)], [2, kind], ...(up === null ? [] : [[3, id(up)]]), ...(slot === undefined ? [] : [[4, slot]]), [6, new Map(fields)], [7, new Map([[2, pos], [3, rot]])]]);
const entry = (n, kind, name, card, model, box) => rec(n, 'souls:kind@1', { fields: [[1, kind], [2, utf8.encode(JSON.stringify({ kind, card: { name: 'n', text: 'c' }, text: { n: name, c: card }, ...(model ? { looks: { model: `upload:${model}` } } : {}), ...(box ? { geometry: { bounds_mm: box } } : {}) }))]] });
const ref = (n) => new Map([[21, id(n)]]), WORD = createHash('sha256').update('trees-old-3').digest();
const RECORDS = [
  rec(1, 'eden:ground@1', { up: null, fields: [[11, [[-9, -9], [9, -9], [9, 9]]]] }),
  entry(2, 'mine:post@1', 'post', 'A post. Licence: CC0 1.0. Made by hand.', A), entry(3, 'mine:awning@1', 'awning', 'An awning.', B, [2000, 100, 2000]),
  entry(4, 'mine:vase@1', 'vase', 'A vase. Licence: The Potter; private to this world.', C), entry(5, 'mine:stool@1', 'stool', 'A stool.'),
  rec(10, 'mine:post@1', { pos: [1_000_000, 0, 1_000_000] }), rec(11, 'mine:post@1', { pos: [20_000_000, 0, 0] }),
  rec(12, 'mine:deck@1', { pos: [2_000_000, 500_000, 0], rot: [H, 0, H, 0] }), rec(13, 'mine:post@1', { up: 12, pos: [1_000_000, 0, 0] }),   // on a deck turned a quarter: it stands at x 2, z -1
  rec(14, 'mine:awning@1', { pos: [5_900_000, 0, 0] }), rec(15, 'mine:awning@1', { pos: [8_000_000, 0, 0] }),   // its middle outside the hall, its edge in it; and one clear of it
  rec(16, 'mine:vase@1', { pos: [0, 0, 0] }), rec(17, 'mine:stool@1', {}), rec(18, 'mine:post@1', { up: 17, slot: 1 }), rec(19, 'souls:body@1'), rec(20, 'eden:floor@1', { fields: [[14, []]] }),
  rec(30, 'eden:place@1', { fields: [[4, ref(100)], [11, [[-5000, -5000], [5000, -5000], [5000, 5000], [-5000, 5000]]], [20, 'eden:area'], [101, ref(101)], [106, ref(102)]] }),
  rec(31, 'eden:place@1', { fields: [[4, WORD], [11, [[-9000, -9000], [9000, -9000], [9000, 9000]]], [20, 'eden:area']] }),
];
const SAID = enc([[id(100), utf8.encode('Old Hall')], [id(101), utf8.encode('the hall\nmain house')], [id(102), utf8.encode('Where people meet.')], [WORD, utf8.encode('trees-old-3')]]);

test('a world\'s things: where each stands, its model or why none, and what is in a named place', () => {
  const t = thingsOf({ records: RECORDS, said: [SAID] }, cbor), by = Object.fromEntries(t.kinds.map((k) => [k.name, k]));
  assert.deepEqual(Object.keys(by).sort(), ['awning', 'deck', 'post', 'stool', 'vase'], 'no ground, floor, body or place among the things');
  assert.deepEqual([by.post.count, by.post.at.length, by.post.unplaced], [4, 3, 1], 'the one in a slot is counted, not placed');
  assert.deepEqual(by.post.at[2][0], [2, 0.5, -1], 'its frame\'s turn and place are taken');
  assert.deepEqual([by.post.licence, by.vase.licence, by.vase.why, by.vase.model, by.stool.why], ['CC0 1.0', 'The Potter; private to this world', 'licence', null, 'no-model-file']);
  assert.deepEqual(t.places.map((p) => [p.name, p.others, p.about]), [['Old Hall', ['the hall', 'main house'], 'Where people meet.']], 'an import\'s internal name is no place');
  const { models, left } = partsOf(t, t.places[0]);
  assert.deepEqual(models.map((m) => [m.name, m.at.length]), [['post', 2], ['awning', 1]]);
  assert.deepEqual(left.map((x) => [x.name, x.count, x.why]).sort(), [['deck', 1, 'no-model-file'], ['stool', 1, 'no-model-file'], ['vase', 1, 'licence']]);
  const { by: names } = addresses(t);
  assert.ok(names.get('old-hall').place && names.get('main-house').place && names.get('post').kind && !names.has('vase'));
  const j = thingsJson(t, { name: 'W', url: 'https://x.test/w/w/', readAt: 'now' });
  assert.deepEqual([j.places[0].glb, j.places[0].inGlb, j.things.find((x) => x.name === 'post').glb, j.things.find((x) => x.name === 'vase').glb], ['https://x.test/w/w/things/old-hall.glb', 3, `https://x.test/w/w/v2/uploads/${A}`, null]);
});

test('names, licences and outlines', () => {
  assert.deepEqual([slugOf('Café & Bar'), slugOf('../x'), slugOf('--')], ['cafe-bar', 'x', '']);
  assert.deepEqual([licenceIn('x. Licence: CC BY 4.0. Source: y'), licenceIn('License: MIT'), licenceIn('no words')], ['CC BY 4.0', 'MIT', null]);
  assert.deepEqual([inside([0, 0], [[-1, -1], [1, -1], [1, 1], [-1, 1]]), inside([2, 0], [[-1, -1], [1, -1], [1, 1], [-1, 1]])], [true, false]);
});

test('several models join into one file, each kept once, every reference renumbered', () => {
  const upright = [0, 0, 0, 1];
  const { bytes, left } = joinGlbs({ name: 'Hall', origin: [10, 20], without: [{ name: 'chair', count: 2, why: 'no-model-file' }], models: [
    { name: 'post', licence: 'CC0', bytes: model(0), at: [[[10, 0, 20], upright], [[11, 0, 20], upright]] },
    { name: 'awning', bytes: model(5), at: [[[10, 2, 21], [0, 1, 0, 1]]] },
    { name: 'bones', bytes: model(0, { extra: { skins: [{ joints: [0] }] } }), at: [[[0, 0, 0], upright]] },
    { name: 'gone', bytes: null, at: [[[0, 0, 0], upright]] }, { name: 'bad', bytes: Buffer.from('not a model at all, no'), at: [[[0, 0, 0], upright]] },
    { name: 'linked', bytes: model(0, { extra: { images: [{ uri: 'https://elsewhere.example/x.png' }] } }), at: [[[0, 0, 0], upright]] }] });
  assert.deepEqual(left.map((x) => [x.name, x.why]), [['bones', 'has-a-skeleton'], ['gone', 'no-longer-served'], ['bad', 'unreadable'], ['linked', 'names-another-file']]);
  const { json: j, bin } = readGlb(bytes);
  assert.equal(bytes.readUInt32LE(8), bytes.length);
  assert.deepEqual([j.meshes.length, j.images.length, j.accessors.length, j.buffers.length, j.buffers[0].byteLength], [2, 2, 2, 1, 80]);
  assert.deepEqual(j.nodes[0].children.map((i) => [j.nodes[i].name, j.nodes[i].translation]), [['post 1', [0, 0, 0]], ['post 2', [1, 0, 0]], ['awning', [0, 2, 1]]]);
  assert.ok(Math.abs(Math.hypot(...j.nodes[j.nodes[0].children[2]].rotation) - 1) < 1e-9);
  const p = j.meshes[1].primitives[0], v = j.bufferViews[j.accessors[p.attributes.POSITION].bufferView];
  assert.equal(bin.readFloatLE(v.byteOffset), 5, 'the second model\'s own corners');
  const pic = j.bufferViews[j.images[j.textures[j.materials[p.material].pbrMetallicRoughness.baseColorTexture.index].source].bufferView];
  assert.deepEqual([...bin.subarray(pic.byteOffset, pic.byteOffset + 4)], [1, 2, 3, 4]);
  assert.equal(j.asset.copyright, 'post: CC0');
  assert.deepEqual([j.nodes[0].extras.worldOrigin, j.nodes[0].extras.leftOut.map((x) => x.name)], [[10, 0, 20], ['chair', 'bones', 'gone', 'bad', 'linked']], 'the file itself says where it stood and what it lacks');
});

test('a compressed model keeps its own fallback buffer, and its bytes are found where they were laid', () => {
  const packed = writeGlb({ asset: { version: '2.0' }, extensionsUsed: ['EXT_meshopt_compression'], extensionsRequired: ['EXT_meshopt_compression'], scenes: [{ nodes: [0] }], nodes: [{ mesh: 0 }],
    buffers: [{ byteLength: 8 }, { byteLength: 36, extensions: { EXT_meshopt_compression: { fallback: true } } }], bufferViews: [{ buffer: 1, byteLength: 36, extensions: { EXT_meshopt_compression: { buffer: 0, byteOffset: 4, byteLength: 4, byteStride: 12, count: 3, mode: 'ATTRIBUTES' } } }],
    accessors: [{ bufferView: 0, componentType: 5126, count: 3, type: 'VEC3' }], meshes: [{ primitives: [{ attributes: { POSITION: 0 } }] }] }, Buffer.from([0, 0, 0, 0, 9, 9, 9, 9]));
  const at = [[[0, 0, 0], [0, 0, 0, 1]]], { json: j, bin } = readGlb(joinGlbs({ name: 'x', models: [{ name: 'a', bytes: model(0), at }, { name: 'b', bytes: packed, at }, { name: 'c', bytes: packed, at }] }).bytes);
  for (const i of [2, 3]) { const v = j.bufferViews[i], c = v.extensions.EXT_meshopt_compression; assert.ok(j.buffers[v.buffer].extensions.EXT_meshopt_compression.fallback); assert.equal(c.buffer, 0); assert.equal(bin[c.byteOffset], 9); }
  assert.deepEqual([j.buffers.length, j.extensionsRequired], [3, ['EXT_meshopt_compression']]);
});

test('the launcher: a stranger takes a building with two requests, and is told what there is when the name is wrong', async (t) => {
  const dir = mkdtempSync(join(tmpdir(), 'launcher-things-')), webDir = join(dir, 'web'), templatesDir = join(dir, 'templates'), clientDir = join(dir, 'client');
  for (const d of [webDir, templatesDir, clientDir]) mkdirSync(d);
  copyFileSync(new URL('../../apps/web/index.html', import.meta.url).pathname, join(webDir, 'index.html'));
  writeFileSync(join(clientDir, 'replica_bg.wasm'), 'wasm');
  writeFileSync(join(clientDir, 'replica.js'), `export default async function init() {}
export class StreamPlayer { static fromBaseline() { return new StreamPlayer(); } playDeferred() {} verify() {} snapshot() { return Uint8Array.from(atob('${Buffer.from(enc(RECORDS)).toString('base64')}'), (c) => c.charCodeAt(0)); } }`);
  const baseline = enc(new Map([[1, 2]])), g = `/s/eden/g/${createHash('sha256').update(baseline).digest('hex')}/`, asked = [];
  const files = new Map([['/s/eden/pointer', enc(new Map([[1, null], [3, new Uint8Array(34).fill(7)], [8, createHash('sha256').update(baseline).digest()]]))], [`/headers/${'07'.repeat(34)}`, Uint8Array.of(1)],
    [`${g}baseline`, baseline], [`${g}baseline.text`, SAID], [`/v2/uploads/${A}`, model(0)], [`/v2/uploads/${B}`, model(5)]]);
  const fails = new Map([[`${g}baseline`, 1], [`/v2/uploads/${B}`, 3]]);   // times each is refused before it answers
  const world = createServer((req, res) => { asked.push(req.url); const n = fails.get(req.url); if (n) { fails.set(req.url, n - 1); res.writeHead(503).end(); return; } const b = files.get(req.url); if (b) res.writeHead(200).end(b); else res.writeHead(404).end(); });
  await new Promise((ok) => world.listen(0, '127.0.0.1', ok));
  t.after(() => { world.closeAllConnections(); world.close(); });
  const port = world.address().port, P = await testPort(5), base = `http://127.0.0.1:${P + 4}`, fake = new URL('./fake-world.mjs', import.meta.url).pathname, binding = join(dir, 'binding.json'), routesFile = join(dir, 'routes.json');
  const L = await openLauncher({ port: P + 4, range: [P, P + 3], dataDir: join(dir, 'data'), webDir, templatesDir, eager: 0, log: () => {}, cutoverBindingFile: binding, publicOrigin: base, soulNamesOrigin: `http://127.0.0.1:${port}`,
    command: (w, p) => ({ cmd: process.execPath, args: [fake], env: { ...process.env, WORLD_KEY: w.slug, PORT: String(p) } }) });
  t.after(async () => { await L.close(); rmSync(dir, { recursive: true, force: true }); });
  const eden = (await (await fetch(`${base}/__sim/worlds`, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ name: 'Eden' }) })).json()).slug;
  writeFileSync(routesFile, JSON.stringify({ schema: 'souls/world-routes/1', worlds: { eden: { canonical: true, stream: '/s/eden/', gateway: `http://127.0.0.1:${port}` } } }));
  writeFileSync(binding, JSON.stringify({ oldWorldId: `${eden}-1`, canonicalSlug: 'eden', routesFile, clientDir }));
  await new Promise((ok) => setTimeout(ok, 1100));   // the launcher looks at the binding file once a second

  const url = `${base}/w/${eden}/`, about = await (await fetch(`${url}llms.txt`)).text();
  assert.ok(about.includes(`${url}things.json`), about);
  const page = await (await fetch(url)).text();
  assert.ok(page.replace(/<[^>]+>/g, ' ').includes(`${url}things.json`), 'the page\'s text says where');
  assert.ok(page.slice(0, page.indexOf('</head>')).includes(`<link rel="alternate" type="application/json" href="${url}things.json"`), 'and so does its head, for a reader that cuts the page short');
  const many = await Promise.all(Array.from({ length: 5 }, () => fetch(`${url}things.json`)));
  assert.deepEqual(many.map((r) => [r.status, r.headers.get('access-control-allow-origin')]), Array(5).fill([200, '*']));
  assert.equal(asked.filter((u) => u.endsWith('pointer')).length, 2, 'one read for all of them, made again when it broke');
  const hall = (await many[0].json()).places[0];
  assert.equal((await fetch(hall.glb)).status, 502, 'a model that will not come is a failure, never a hole in the building');
  asked.length = 0;
  const got = await fetch(hall.glb), bytes = Buffer.from(await got.arrayBuffer());
  assert.deepEqual([got.status, got.headers.get('content-type'), got.headers.get('x-left-out')], [200, 'model/gltf-binary', '3; see things.json']);
  assert.deepEqual([readGlb(bytes).json.scenes[0].name, readGlb(bytes).json.nodes[0].children.length], ['Old Hall', hall.inGlb]);
  assert.equal((await fetch(hall.glb, { headers: { 'if-none-match': got.headers.get('etag') } })).status, 304);
  assert.equal((await fetch(`${url}things/main-house.glb`)).status, 200, 'by another of its names');
  assert.equal(asked.filter((u) => u === `/v2/uploads/${A}`).length, 1, 'joined once');
  const one = await fetch(`${url}things/post.glb`, { redirect: 'manual' });
  assert.deepEqual([one.status, one.headers.get('location')], [302, `/w/${eden}/v2/uploads/${A}`]);
  const none = await fetch(`${url}things/castle.glb`), said = await none.json();
  assert.equal(none.status, 404);
  assert.match(said.message, /Nothing here is called castle\. These places are: old-hall\./);
});
