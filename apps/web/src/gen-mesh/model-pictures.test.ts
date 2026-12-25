// #10584: a model's picture is closed once the card has it, and decoded again from its file for a card that asks anew.
import test, { type TestContext } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { holdPicture, keepBytes, ModelPicture, picturesBack, picturesForRoom, pictureStats, shrunkTo } from './model-pictures.ts';

type Bitmap = { width: number; height: number; closed: boolean; close(): void };
const bitmap = (width = 1024, height = 1024): Bitmap => ({ width, height, closed: false, close() { this.closed = true; this.width = this.height = 0; } });
/** A card as three r187 fills one (WebGLTextures.uploadTexture): room by source and sampling, filled only when the data is ready. */
function card() {
  type Room = { version: number; shows: unknown };
  let rooms = new Map<string, Room>(), seen = new WeakMap<THREE.Texture, { version: number; room: Room }>(), uploads = 0;
  return { get uploads() { return uploads; },
    /** A lost context comes back empty: three starts again with nothing on the card. */
    lose() { rooms = new Map(); seen = new WeakMap(); },
    draw(t: THREE.Texture) {
      const own = seen.get(t); if (own?.version === t.version || t.version === 0) return own?.room.shows ?? null;
      const key = `${t.source.id}|${t.wrapS}`; let room = rooms.get(key); if (!room) rooms.set(key, room = { version: -1, shows: null });
      if (t.source.version !== room.version) {
        const image = t.image as Bitmap; assert.ok(image.width > 0 && image.height > 0, 'room is made in the right size');
        if (t.source.dataReady) { assert.equal(image.closed, false, 'never a closed picture'); room.shows = image; uploads++; }
        room.version = t.source.version; t.onUpdate?.(t);
      }
      seen.set(t, { version: t.version, room }); return room.shows;
    } };
}
function picture(t: TestContext, decoded: { file: Blob; cap: number }[] = [], fail = { times: 0 }) {
  t.mock.timers.enable({ apis: ['setTimeout'] }); t.after(() => { t.mock.timers.tick(5000); });   // nothing left for the next test's clock
  const first = bitmap(), tex = new ModelPicture(first as unknown as ImageBitmap); tex.needsUpdate = true;
  keepBytes(tex, () => new Blob(['the file']), async (job) => { decoded.push(job); if (fail.times-- > 0) throw new Error('no'); return bitmap() as unknown as ImageBitmap; });
  return { tex, first, decoded };
}
const settle = async () => { for (let i = 0; i < 20; i++) await Promise.resolve(); };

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

test('a later file that wears a released picture in another sampling has it before it is shown; in the same one it asks for nothing', async (t) => {
  const { tex, decoded } = picture(t), a = card(); a.draw(tex); t.mock.timers.tick(2000);
  const same = tex.clone(); await picturesForRoom([same]); assert.equal(decoded.length, 0); assert.ok(a.draw(same));
  const other = tex.clone(); other.wrapS = THREE.MirroredRepeatWrapping; await picturesForRoom([other]); assert.equal(decoded.length, 1); assert.ok(a.draw(other), 'at the first draw');
});
