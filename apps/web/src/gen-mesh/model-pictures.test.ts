// #10584: a model's picture is closed once the card has it, and decoded again from its file for a card that asks anew.
import test, { type TestContext } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { WebGLTextures } from 'three/src/renderers/webgl/WebGLTextures.js';
import { WebGLProperties } from 'three/src/renderers/webgl/WebGLProperties.js';
import { holdPicture, keepBytes, ModelPicture, picturesBack, picturesForRoom, pictureStats, shrunkTo, takePicture, wear } from './model-pictures.ts';

type Bitmap = { width: number; height: number; closed: boolean; close(): void };
const bitmap = (width = 1024, height = 1024): Bitmap => ({ width, height, closed: false, close() { this.closed = true; this.width = this.height = 0; } });
/** three's own textures (WebGLTextures.js), with a stand-in for the card alone: the rules for what is filled when are three's. */
type Room = { size?: string; shows: Bitmap | null };
function card() {
  let bound: Room | null = null, uploads = 0;
  const gl = new Proxy({ createTexture: (): Room => ({ shows: null }), TEXTURE_2D: 1, TEXTURE0: 0, getParameter: () => 0 } as Record<string, unknown>, { get: (o, k: string) => (k in o ? o[k] : /^[A-Z0-9_]+$/.test(k) ? k : () => {}) });
  const state = { bindTexture: (_: unknown, r: Room) => { bound = r; }, activeTexture() {}, pixelStorei() {}, unbindTexture() {},
    texStorage2D: (_t: unknown, _l: number, _f: unknown, w: number, h: number) => { assert.ok(w > 0 && h > 0); bound!.size = `${w}x${h}`; },
    texSubImage2D: (_t: unknown, _l: number, _x: number, _y: number, _f: unknown, _g: unknown, image: Bitmap) => { assert.equal(image.closed, false, 'never a closed picture'); assert.equal(`${image.width}x${image.height}`, bound!.size, 'as large as its room'); bound!.shows = image; uploads++; } };
  const make = () => { const properties = new (WebGLProperties as unknown as new () => { get(o: object): Record<string, unknown> })();
    const textures = new (WebGLTextures as unknown as new (...a: unknown[]) => { setTexture2D(t: THREE.Texture, slot: number): void })(gl, { has: () => false, get: () => null }, state, properties, { maxTextureSize: 4096, maxCubemapSize: 4096, getMaxAnisotropy: () => 16 }, { convert: (x: unknown) => x }, { memory: { textures: 0 } });
    return { properties, textures }; };
  let now = make();
  return { get uploads() { return uploads; }, lose() { now = make(); },
    draw(t: THREE.Texture) { now.textures.setTexture2D(t, 0); return (now.properties.get(t).__webglTexture as Room | undefined)?.shows ?? null; } };
}
function picture(t: TestContext, decoded: { file: Blob; cap: number }[] = [], fail = { times: 0 }) {
  t.mock.timers.enable({ apis: ['setTimeout'] }); t.after(() => { t.mock.timers.tick(5000); });   // nothing left for the next test's clock
  const first = bitmap(), tex = new ModelPicture(first as unknown as ImageBitmap); tex.needsUpdate = true;
  keepBytes(tex, () => new Blob(['the file']), async (job) => { decoded.push(job); if (fail.times-- > 0) throw new Error('no'); return bitmap() as unknown as ImageBitmap; });
  return { tex, first, decoded };
}
const settle = async () => { for (let i = 0; i < 30; i++) await Promise.resolve(); };
/** Draws for a while: pictures, waiting, the sweep. */
async function frames(t: TestContext, cards: ReturnType<typeof card>[], all: THREE.Texture[], n = 6) { for (let i = 0; i < n; i++) { for (const a of cards) for (const x of all) a.draw(x); await settle(); t.mock.timers.tick(700); await settle(); } }
const shown = (a: ReturnType<typeof card>, all: THREE.Texture[]) => all.map((x) => !!a.draw(x));

test('the decoded copy goes after the upload; the card keeps drawing it and nothing is decoded again', async (t) => {
  const { tex, first, decoded } = picture(t), a = card(), was = pictureStats.bytes;
  a.draw(tex); assert.equal(first.closed, false, 'not in the frame of the upload');
  t.mock.timers.tick(2000);
  assert.equal(first.closed, true); assert.deepEqual({ ...(tex.image as object) }, { width: 1024, height: 1024 });
  assert.equal(pictureStats.bytes - was, 1024 * 1024 * 4);
  a.draw(tex); await settle(); assert.equal(a.uploads, 1); assert.equal(decoded.length, 0);
});

test('a card without it (another view, a restored context) gets it again, at the size the page shrank it to', async (t) => {
  const { tex, decoded } = picture(t); shrunkTo(tex, 1024); card().draw(tex); t.mock.timers.tick(2000);
  const b = card(); assert.equal(b.draw(tex), null); await settle();
  assert.equal(decoded.length, 1); assert.equal(decoded[0].cap, 1024); assert.equal(await decoded[0].file.text(), 'the file');
  assert.ok(b.draw(tex), 'drawn'); t.mock.timers.tick(2000); assert.equal((tex.image as Bitmap).closed, undefined, 'and its copy goes again');
  b.draw(tex); await settle(); assert.equal(decoded.length, 1);
});

test('a clone with another way of sampling, made after the copy went, is filled too', async (t) => {
  const { tex, decoded } = picture(t), a = card(); a.draw(tex); t.mock.timers.tick(2000);
  const other = tex.clone(); assert.ok(other instanceof ModelPicture); other.wrapS = THREE.MirroredRepeatWrapping;
  a.draw(other); await settle(); assert.ok(a.draw(other)); assert.ok(a.draw(tex)); assert.equal(decoded.length, 1);
});

test('an update alone never decodes or uploads again; another sampling is decoded first, and the old one stays up meanwhile', async (t) => {
  const { tex, decoded } = picture(t), a = card(), shown = a.draw(tex); t.mock.timers.tick(2000);
  for (let i = 0; i < 3; i++) { tex.needsUpdate = true; assert.equal(a.draw(tex), shown); await settle(); }
  assert.deepEqual([decoded.length, a.uploads], [0, 1]);
  const same = tex.clone(); assert.equal(a.draw(same), shown, 'a clone wears what the card has'); await settle(); assert.equal(decoded.length, 0);
  tex.wrapS = THREE.MirroredRepeatWrapping; tex.needsUpdate = true; assert.equal(a.draw(tex), shown, 'not blank while it is decoded');
  await settle(); assert.equal(decoded.length, 1); assert.ok(a.draw(tex)); assert.equal(a.uploads, 2); assert.equal(a.draw(same), shown);
});

test('after a lost context every texture gets its picture again, clones and samplings alike, each file decoded once', async (t) => {
  const { tex, decoded } = picture(t), a = card(), same = tex.clone(), other = tex.clone(); other.wrapS = THREE.MirroredRepeatWrapping;
  const all = [tex, same, other]; for (const x of all) assert.ok(a.draw(x)); t.mock.timers.tick(2000);
  a.lose(); for (const x of all) assert.equal(a.draw(x), null); await settle(); for (const x of all) assert.ok(a.draw(x)); assert.equal(decoded.length, 1);
  t.mock.timers.tick(2000); assert.equal(tex.source.dataReady, false); a.lose(); for (const x of all) a.draw(x); await settle(); for (const x of all) assert.ok(a.draw(x), 'a second time too');
});

test('a decode that fails is tried again with the next upload', async (t) => {
  const { tex, decoded } = picture(t, [], { times: 1 }); card().draw(tex); t.mock.timers.tick(2000);
  card().draw(tex); await settle(); assert.equal(decoded.length, 1); assert.equal(tex.source.dataReady, false);
  const c = card(); c.draw(tex); await settle(); assert.equal(decoded.length, 2); assert.ok(c.draw(tex));
});

test('pictures back before a new view draws: no empty frame, one decode for all who ask', async (t) => {
  const { tex, decoded } = picture(t); card().draw(tex); t.mock.timers.tick(2000);
  await Promise.all([picturesBack([tex]), picturesBack([tex, tex.clone()])]);
  assert.equal(decoded.length, 1); assert.ok(card().draw(tex));
  await picturesBack([new THREE.Texture(), tex]); assert.equal(decoded.length, 1);
});

test('a held picture stays decoded until it is let go', async (t) => {
  const { tex, first } = picture(t), a = card(); a.draw(tex);
  const letGo = await holdPicture(tex); t.mock.timers.tick(5000); assert.equal(first.closed, false);
  letGo(); letGo(); card().draw(tex); t.mock.timers.tick(2000); assert.equal(first.closed, true);
});

test('a texture without a file keeps its picture', (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const image = bitmap(), plain = new ModelPicture(image as unknown as ImageBitmap); plain.needsUpdate = true;
  card().draw(plain); t.mock.timers.tick(5000); assert.equal(image.closed, false);
});

for (const [name, change] of [['ways of sampling', (x: THREE.Texture) => { x.wrapS = THREE.RepeatWrapping; }], ['colour spaces', (x: THREE.Texture) => { x.colorSpace = THREE.SRGBColorSpace; }]] as const)
  test(`one picture worn in two ${name} comes back in both after a lost context`, async (t) => {
    const { tex } = picture(t), a = card(), other = tex.clone(); change(other); const all = [tex, other];
    await frames(t, [a], all); assert.deepEqual(shown(a, all), [true, true]); assert.equal(tex.source.dataReady, false);
    a.lose(); await frames(t, [a], all, 20); assert.deepEqual(shown(a, all), [true, true]); assert.equal(tex.source.dataReady, false, 'and its copy goes again');
  });

test('two views lose their cards at once: both get both ways of sampling', async (t) => {
  const { tex } = picture(t), a = card(), b = card(), other = tex.clone(); other.wrapS = THREE.RepeatWrapping; const all = [tex, other];
  await frames(t, [a, b], all); a.lose(); b.lose();
  for (const x of all) { a.draw(x); b.draw(x); } await settle();
  assert.deepEqual(shown(a, all), [true, true]); assert.deepEqual(shown(b, all), [true, true]);
});

test('worn in a second way after the copy went, and then the first changes its own', async (t) => {
  const { tex, decoded } = picture(t), a = card(); await frames(t, [a], [tex]);
  const other = tex.clone(), all = [tex, other]; other.wrapS = THREE.RepeatWrapping; await frames(t, [a], all); assert.deepEqual(shown(a, all), [true, true]);
  tex.wrapT = THREE.RepeatWrapping; tex.needsUpdate = true; await frames(t, [a], all); assert.deepEqual(shown(a, all), [true, true]);
  const n = decoded.length, up = a.uploads; await frames(t, [a], all, 20); assert.deepEqual([decoded.length, a.uploads], [n, up], 'and then it rests');
});

test('a decode that fails after a lost context is tried again while the page only draws', async (t) => {
  const fail = { times: 0 }, { tex, decoded } = picture(t, [], fail), a = card(); await frames(t, [a], [tex]);
  a.lose(); fail.times = 3; await frames(t, [a], [tex], 3); assert.equal(decoded.length, 2, 'after 1 s, not in every frame');
  await frames(t, [a], [tex], 10); assert.equal(decoded.length, 4); assert.ok(a.draw(tex));
});

test('a new view asks just before the copy would go: its first picture is not empty', async (t) => {
  const { tex, first } = picture(t), a = card(), b = card(); a.draw(tex); t.mock.timers.tick(1990);
  await picturesBack([tex]); t.mock.timers.tick(20); assert.ok(b.draw(tex)); t.mock.timers.tick(2000); assert.equal(first.closed, true, 'and then it goes');
});

test('one of two that share a picture is removed, the other stays; the removed one comes back', async (t) => {
  const { tex } = picture(t), a = card(), twin = tex.clone(); await frames(t, [a], [tex, twin]);
  twin.dispose(); await frames(t, [a], [tex]); assert.ok(a.draw(tex)); await frames(t, [a], [tex, twin]); assert.ok(a.draw(twin));
  tex.dispose(); twin.dispose(); await frames(t, [a], [tex, twin]); assert.deepEqual(shown(a, [tex, twin]), [true, true]);
});

test('two wear one picture; after a lost context the one that was drawn first is not drawn again: the other still gets it', async (t) => {
  const { tex } = picture(t), a = card(), twin = tex.clone(); await frames(t, [a], [tex, twin]);
  a.lose(); a.draw(tex); a.draw(twin); await settle();   // three tells only of the first one that its room is empty
  await frames(t, [a], [twin]); assert.ok(a.draw(twin));
});

test('a later file that wears a released picture in another sampling has it before it is shown; in the same one it asks for nothing', async (t) => {
  const { tex, decoded } = picture(t), a = card(); a.draw(tex); t.mock.timers.tick(2000);
  const same = tex.clone(); await picturesForRoom([same]); assert.equal(decoded.length, 0); assert.ok(a.draw(same));
  const other = tex.clone(); other.wrapS = THREE.MirroredRepeatWrapping; await picturesForRoom([other]); assert.equal(decoded.length, 1); assert.ok(a.draw(other), 'at the first draw');
});

test('two files hold the same picture; after a lost context only the later file is drawn: it gets the picture', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] }); t.after(() => { t.mock.timers.tick(5000); });
  const again = async () => bitmap() as unknown as ImageBitmap, bytes = () => new Blob(['the file']), a = card();
  const one = wear(takePicture(bitmap() as unknown as ImageBitmap, 'two-files')!); keepBytes(one, bytes, again);
  const two = wear(takePicture(null, 'two-files')!); keepBytes(two, bytes, again); assert.equal(one.source, two.source);
  await frames(t, [a], [one, two]); a.lose(); a.draw(one); a.draw(two); await settle();
  await frames(t, [a], [two]); assert.ok(a.draw(two));
});

test('all who wore a picture are removed and its file comes again, as Souls do when the page mounts its world anew: there at the first draw (#10667)', async (t) => {
  const { tex, decoded } = picture(t), a = card(), again = tex.clone(); a.draw(tex); t.mock.timers.tick(2000);
  tex.dispose(); await picturesForRoom([again]); assert.equal(decoded.length, 1); assert.ok(a.draw(again), 'at the first draw');
  t.mock.timers.tick(2000); assert.equal((again.image as Bitmap).closed, undefined, 'and its copy goes again');
});
