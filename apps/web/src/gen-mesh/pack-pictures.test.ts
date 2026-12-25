// #10595: a packed picture takes the plain one's place only when it is finished and close enough, and the plain one comes back.
import test, { type TestContext } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
Object.assign(globalThis, { location: { search: '?tex=packed', hash: '', href: 'http://page.invalid/?tex=packed' } });
const { holdPicture, keepBytes, ModelPicture, picturesForRoom, wayOf } = await import('./model-pictures.ts');
const { closeEnough, nextPart, packPictures, packedStats } = await import('./pack-pictures.ts');
type Picture = InstanceType<typeof ModelPicture>;

type Room = { version: number; shows: string | null; name: number };
const bitmap = (width: number, height: number) => ({ width, height, close() { this.width = this.height = 0; } });
/** A card as three r187 keeps one: room by source and way of sampling, `dispose` gives it up, an update fills it when the data is ready. */
function card() {
  let rooms = new Map<THREE.Texture['source'], Map<string, Room & { worn: number }>>(), props = new Map<object, { __webglTexture: Room; version: number; key: string }>(), names = 0;
  const heard = new Set<THREE.Texture>(), listeners = new Map<string, () => void>(); let lost = false, signalled = true;
  const drop = (e: { target: THREE.Texture }) => { const t = e.target, p = props.get(t); if (!p) return; props.delete(t); const m = rooms.get(t.source); assert.ok(m, 'let go while it still wears the same source'); const r = m.get(p.key)!; if (!--r.worn) m.delete(p.key); };
  const draw = (t: THREE.Texture): string | null => {
    const own = props.get(t); if (own?.version === t.version || t.version === 0) return own?.__webglTexture.shows ?? null;
    if (!heard.has(t)) { heard.add(t); t.addEventListener('dispose', drop as never); }
    const m = rooms.get(t.source) ?? new Map<string, Room & { worn: number }>(); rooms.set(t.source, m); const key = wayOf(t); let r = m.get(key), fresh = false;
    if (!r) { fresh = true; m.set(key, r = { version: -1, shows: null, name: ++names, worn: 0 }); }
    if (own?.key !== key) r.worn++;
    props.set(t, { __webglTexture: r, version: t.version, key });
    if (fresh || r.version !== t.source.version) {
      r.version = t.source.version;
      if ((t as { isCompressedTexture?: boolean }).isCompressedTexture) assert.equal(t.mipmaps.length, 11, 'room for every step'); else if (t.source.dataReady) r.shows = 'plain';
      t.onUpdate?.(t);
    }
    return r.shows;
  };
  const gl = { getExtension: () => null, isContextLost: () => lost, fenceSync: () => ({}), flush() {}, deleteSync() {}, getSyncParameter: () => (signalled ? 1 : 0), SIGNALED: 1, SYNC_STATUS: 2, SYNC_GPU_COMMANDS_COMPLETE: 3 };
  const renderer = { getContext: () => gl, initTexture: draw, resetState() {}, properties: { has: (o: object) => props.has(o), get: (o: object) => props.get(o) ?? {} }, domElement: { addEventListener: (n: string, f: () => void) => listeners.set(n, f), removeEventListener: (n: string) => listeners.delete(n) } };
  return { draw, renderer: renderer as unknown as THREE.WebGLRenderer, has: (t: THREE.Texture) => props.has(t), rooms: () => [...rooms.values()].reduce((n, m) => n + m.size, 0), wait(on: boolean) { signalled = !on; },
    lose() { lost = true; listeners.get('webglcontextlost')?.(); rooms = new Map(); props = new Map(); heard.clear(); lost = false; listeners.get('webglcontextrestored')?.(); } };
}
const good = { dB: 45, far: 0, worst: 40, alpha: 60 };
function packer(o: { reads?: boolean; came?: () => typeof good; fails?: boolean } = {}) {
  const p = { packed: 0, reads: () => o.reads ?? true, ready: () => true, dispose() {}, closeness: () => [(o.came ?? (() => good))()], *measure() { yield; },
    *parts(_: string, task: { from: Room; to: Room }) { yield; if (o.fails) throw new Error('no'); assert.equal(task.from.shows, 'plain'); yield; task.to.shows = 'packed'; p.packed++; } };
  return p;
}
function page(t: TestContext, o: Parameters<typeof packer>[0] = {}) {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const a = card(), frames: (() => void)[] = [], p = packer(o), end = packPictures(a.renderer, (f) => { frames.push(f); }, () => p as never);
  t.after(() => { end(); t.mock.timers.tick(5000); });
  const frame = () => { for (const f of frames.splice(0)) f(); };
  return { ...a, p, end, frame, frames: async (n = 40) => { for (let i = 0; i < n; i++) { frame(); await Promise.resolve(); } } };
}
let decodes = 0;
function picture(w = 1024, h = 1024): Picture { const t = new ModelPicture(bitmap(w, h) as never); t.flipY = false; t.needsUpdate = true; keepBytes(t, () => new Blob(['x']), async () => { decodes++; return bitmap(w, h) as never; }); return t; }
const settle = async () => { for (let i = 0; i < 20; i++) await Promise.resolve(); };

test('the plain picture is shown until the packed one is finished; then every wearer shows that, and the plain one leaves the card', async (t) => {
  const v = page(t), tex = picture(), same = tex.clone(); v.draw(tex); v.draw(same);
  for (let i = 0; i < 4; i++) { v.frame(); assert.equal(v.draw(tex), 'plain'); }
  await v.frames(); assert.equal(v.draw(tex), 'packed'); assert.equal(v.draw(same), 'packed'); assert.equal(v.rooms(), 1); assert.equal(v.p.packed, 1, 'once for both');
  assert.equal(v.draw(tex.clone()), 'packed', 'a clone made later wears it too'); tex.needsUpdate = true; assert.equal(v.draw(tex), 'packed');
});

test('one that came out too far off, went wrong, has the wrong size or never gets its answer stays plain', async (t) => {
  for (const [o, w, why] of [[{ came: () => ({ ...good, dB: 30 }) }, 1024, 'close'], [{ fails: true }, 1024, 'error'], [{}, 1022, 'size'], [{}, 64, 'small']] as const) {
    await t.test(JSON.stringify([Object.keys(o), w]), async (t) => { t.mock.method(console, 'warn', () => {}); const v = page(t, o), tex = picture(w, w), was = packedStats.left[why] ?? 0; v.draw(tex); await v.frames(); assert.equal(v.draw(tex), 'plain'); assert.equal(v.rooms(), 1, 'no room left over'); assert.equal(packedStats.left[why], was + 1); });
  }
  await t.test('no answer', async (t) => { const v = page(t), tex = picture(); v.wait(true); v.draw(tex); await v.frames(700); assert.equal(v.draw(tex), 'plain'); assert.equal(packedStats.left.answer, 1); assert.equal(v.rooms(), 1); });
});

test('a card that cannot read the format: nothing happens', async (t) => {
  const v = page(t, { reads: false }), tex = picture(); v.draw(tex); await v.frames(); assert.equal(v.draw(tex), 'plain'); assert.equal(v.p.packed, 0);
});

test('after a lost card the plain picture is decoded again, drawn, and packed again', async (t) => {
  const v = page(t), tex = picture(); v.draw(tex); await v.frames(); t.mock.timers.tick(2000); assert.equal(v.draw(tex), 'packed'); const was = decodes;
  v.lose(); await settle(); v.draw(tex); await settle(); assert.equal(decodes, was + 1); assert.equal(v.draw(tex), 'plain'); await v.frames(); assert.equal(v.draw(tex), 'packed');
});

test('whoever needs the points gets the plain picture, and it is not packed while it is held', async (t) => {
  const v = page(t), tex = picture(); v.draw(tex); await v.frames(); t.mock.timers.tick(2000);
  const letGo = await holdPicture(tex); assert.ok((tex.image as { close?: unknown }).close); assert.equal(v.draw(tex), 'plain'); await v.frames(); assert.equal(v.draw(tex), 'plain'); letGo();
});

test('a file that comes later with the same picture wears the packed one; in another sampling it gets the plain one, and nobody goes black', async (t) => {
  const v = page(t), tex = picture(), plain = tex.source; v.draw(tex); await v.frames(); t.mock.timers.tick(2000);
  const wear = () => { const x = new ModelPicture(); x.source = plain; x.flipY = false; x.version = 1; return x; };
  const later = wear(); await picturesForRoom([later]); assert.equal(v.draw(later), 'packed');
  const other = wear(); other.wrapS = THREE.MirroredRepeatWrapping; await picturesForRoom([other]); assert.equal(v.draw(other), 'plain'); assert.equal(v.draw(tex), 'packed');
});

test('a packed picture drawn by another card is plain again everywhere, and stays so', async (t) => {
  const v = page(t), b = card(), tex = picture(); v.draw(tex); await v.frames(); t.mock.timers.tick(2000);
  b.draw(tex); await settle(); await settle(); assert.equal(b.draw(tex), 'plain'); assert.equal(v.draw(tex), 'plain'); await v.frames(); assert.equal(v.draw(tex), 'plain');
});

test('the end gives every picture back plain', async (t) => {
  const v = page(t), tex = picture(); v.draw(tex); await v.frames(); assert.equal(v.draw(tex), 'packed'); v.end(); v.draw(tex); await settle(); assert.equal(v.draw(tex), 'plain');
});

test('no numbers, no packed picture', () => { assert.equal(closeEnough([]), false); assert.equal(closeEnough([good]), true); assert.equal(closeEnough([{ ...good, dB: NaN }]), false); assert.ok(packedStats.packed >= 0); });

test('a part grows on a quick card and shrinks on a slow one, until it takes the card less than 2 ms', () => {
  for (const [msPerThousand, name] of [[0.05, 'quick'], [0.8, 'middling'], [1.5, 'slow']] as const) {
    let blocks = 2048; for (let i = 0; i < 12; i++) blocks = nextPart(blocks, blocks / 1000 * msPerThousand);
    assert.ok(blocks / 1000 * msPerThousand < 2, name); assert.equal(nextPart(blocks, blocks / 1000 * msPerThousand), blocks, 'and stays');
  }
});
