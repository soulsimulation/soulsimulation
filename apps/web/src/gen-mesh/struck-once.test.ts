// #10973: one stroke, one sound, at the stroke's moment. The sound layer's own tick, in a fake browser that writes down when its
// tone starts, over a wind chime as the page draws a placed one: by the library's def, which has a sound of its own for the
// change of its rings. That change is on the page with the part, before the stroke is shown.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { mock, test } from 'node:test';
import { arrivalMark } from '../start/arrival-marks.ts';
import { WorldFacts } from '../camera/world-facts.ts';
import type { NodeRec, PartRec } from '../v2-engine/source/source.ts';
import { placedDef } from '../v2-engine/source/stream-scene.ts';
import { setV2History } from '../v2-engine/history.ts';
import { setLinkEnds } from './link-ends.ts';

const tones: number[] = [], world = { seconds: 0 };
const param = () => ({ value: 0, setValueAtTime() {}, setTargetAtTime() {}, exponentialRampToValueAtTime() {}, linearRampToValueAtTime() {}, cancelScheduledValues() {} });
class FakeAudio {
  state = 'running'; sampleRate = 8000; currentTime = 0; destination = {};
  resume() { return Promise.resolve(); }
  node() { return { gain: param(), frequency: param(), Q: param(), playbackRate: param(), delayTime: param(), type: '', buffer: null, loop: false, loopStart: 0, connect: (to: unknown) => to, disconnect() {}, start() {}, stop() {} }; }
  createGain() { return this.node(); } createAnalyser() { return this.node(); } createBiquadFilter() { return this.node(); } createBufferSource() { return this.node(); } createDelay() { return this.node(); }
  /** Only a struck chime's own tone counts (1600 Hz): the surroundings make tones too. */
  createOscillator() { let hz = 0; const frequency = { ...param(), get value() { return hz; }, set value(v: number) { hz = v; }, setValueAtTime(v: number) { hz = v; } }; return { ...this.node(), frequency, start: () => { if (hz === 1600) tones.push(world.seconds); } }; }
  createBuffer(_n: number, length: number) { return { length, getChannelData: () => new Float32Array(length) }; }
}
const quiet = { hidden: false, addEventListener() {}, removeEventListener() {}, querySelector: () => ({}), createElement: () => ({ play: () => Promise.resolve(), pause() {}, load() {}, addEventListener() {}, removeEventListener() {}, removeAttribute() {} }) };
for (const [name, value] of Object.entries({ window: globalThis, document: quiet, location: new URL('http://offline.invalid/w/fixture'), addEventListener() {}, removeEventListener() {}, AudioContext: FakeAudio, BroadcastChannel: undefined })) Object.defineProperty(globalThis, name, { value, configurable: true, writable: true });
mock.timers.enable({ apis: ['setInterval'] });
const { soundGesture, startSoundLayer } = await import('./sound.ts');
startSoundLayer(); soundGesture(); arrivalMark('card-done');

const Q = 2 ** 30, chime = JSON.parse(readFileSync(new URL('../../../../content/kinds/music/wind_chime.json', import.meta.url), 'utf8')), def = placedDef('eden:wind_chime@9')!;
const node = (id: string, kind: string, parent: string | null, extra: Partial<NodeRec> = {}): NodeRec => ({ id, kind, parent, slot: null, pos: [0, 0, 0], rot: [Q, 0, 0, 0], at: null, ...extra });
const part = (n: number, happened: PartRec['happened'] = []): PartRec => ({ number: n, from: n * 1e6, to: (n + 1) * 1e6, nodes: [], removed: [], samples: [], hash: true, happened });
let scene = 0;
/** The world seconds at which a tone starts, a tick every 100 ms from 1 to 6 s; the news of a ring at 3.3 s comes at 2 s. */
const rung = (entry: object, told = true): number[] => {
  const f = new WorldFacts(), state = { rings: 0 }, id = `c${++scene}`, chimed = { id, def: def.ref, in: { parent: 'world' }, p: [4, 0, 2], state };
  f.snapshot({ removed: [], nodes: [node('ground', 'eden:ground@1', null), node('k1', 'souls:kind@1', null, { defines: 'eden:wind_chime@9', entry: Buffer.from(JSON.stringify(entry)) }), node('c1', 'eden:wind_chime@9', 'ground', { pos: [4_000_000, 0, 2_000_000] })] });
  setLinkEnds(told ? { struck: () => f.struck(), ends: () => [], holders: () => [], at: () => null } as never : null);
  const model = { editSeq: scene, entities: new Map([[id, chimed]]), resolvedDef: () => def, worldPose: () => ({ x: 4, y: 0, z: 2, s: 1, yaw: 0 }), terrain: { peek: () => 0, sample: () => 0 }, ground: () => ({ extent: [-50, -50, 50, 50] }), state: { sky: {}, look: {}, weather: {} } };
  (globalThis as { __soulsEntity?: unknown }).__soulsEntity = { layer: { model, groundAt: () => 0 }, camera: { position: { x: 4, y: 1.6, z: 4 } }, residents: () => [], get worldSeconds() { return world.seconds; } };
  tones.length = 0;
  for (let n = 10; n <= 60; n++) {
    world.seconds = n / 10;
    if (n === 20) { f.part(part(2, [{ at: 3_300_000, node: 'c1', field: 28, to: 1 }])); state.rings = 1; }
    mock.timers.tick(100);
  }
  return [...new Set(tones)];
};

test('a wind chime drawn by the library\'s def is heard once a ring, when the hand strikes it', () => {
  assert.equal((def.components as { sound?: { mode?: string } }).sound?.mode, 'change', 'the def has a sound of its own');
  assert.deepEqual(rung(chime), [3.3]);
});

test('a def\'s own sound for a change is heard as it was where the world tells no stroke that sounds the same', () => {
  assert.deepEqual(rung({ ...chime, forms: undefined }), [2], 'the entry does not say which stroke sounds');
  assert.deepEqual(rung(chime, false), [2], 'the page does not read the world\'s parts');
  const bell = { ...chime, looks: { ...chime.looks, table: chime.looks.table.map((r: object) => ({ ...r, sound: 'bell' })) } };
  assert.deepEqual(rung(bell), [2], 'the entry\'s stroke is another sound, a bell');
});

test('live again after looking back, a ring is heard at its moment, though a window of the past that is kept reaches past it', () => {
  setV2History({ stop() {}, struck: () => [] } as never);   // read before the ring: it knows of none
  try { assert.deepEqual(rung(chime), [3.3]); } finally { setV2History(null); }
});

test('looking back, a ring is heard once too, by the strokes of the time shown', () => {
  const past = { stop() {}, struck: () => [{ at: 3_300_000, place: [4, 0, 2], sounds: [{ sound: 'chime', reach_mm: 12_000, volume_permille: 500 }] }] };
  const back = (strokes: boolean, was?: null) => {
    const id = `c${++scene}`, state = { rings: 0 }, chimed = { id, def: def.ref, in: { parent: 'world' }, p: [4, 0, 2], state };
    setLinkEnds({ struck: () => [], ends: () => [], holders: () => [], at: () => null } as never);   // the live world told none of it
    setV2History((strokes ? { ...past, was: () => undefined } : { stop() {}, struck: () => null, was: () => was }) as never);
    const model = { editSeq: scene, entities: new Map([[id, chimed]]), resolvedDef: () => def, worldPose: () => ({ x: 4, y: 0, z: 2, s: 1, yaw: 0 }), terrain: { peek: () => 0, sample: () => 0 }, ground: () => ({ extent: [-50, -50, 50, 50] }), state: { sky: {}, water: null } };
    (globalThis as { __soulsEntity?: unknown }).__soulsEntity = { layer: { model, groundAt: () => 0 }, camera: { position: { x: 4, y: 1.6, z: 4 } }, residents: () => [], get past() { return world.seconds >= 2 && world.seconds < 5; }, get worldSeconds() { return world.seconds; } };   // live, back from 2 to 5 s, live
    tones.length = 0;
    for (let n = 10; n <= 60; n++) { world.seconds = n / 10; if (n === 33) state.rings = 1; mock.timers.tick(100); }
    setV2History(null);
    return [...tones];
  };
  assert.deepEqual(back(true), [3.3]);
  assert.deepEqual(back(false), [], 'a ring of today is not heard in a past whose strokes are not read yet');
  assert.deepEqual(back(false, null), [], 'nor on the way back to the present, where the bell was not there then');
});

test('looking back, a thing sounds by its state of then: a tap that ran is heard, one that was off or not there is silent, and today is as it was', () => {
  const made = (name: string, kind: string) => ({ ref: `x/${name}@1`, name, hash: name, tags: [name], state: { on: { type: 'bool' } }, components: { sound: { kind, when: 'on', radius: 20 } }, params: {}, slots: [], surfaces: [], parts: [], solids: [] }), defs = [made('tap', 'water'), made('jukebox', 'music')];
  type Seen = { state(): { jukebox: { near: boolean }; heard: { id: string }[] } };
  const heard = (today: boolean, was: object | null | undefined, past = true) => {
    const id = `t${++scene}`, things = defs.map((d, i) => ({ id: id + i, def: d.ref, in: { parent: 'world' }, p: [4, 0, 2], state: { on: today } }));
    setLinkEnds(null); setV2History({ stop() {}, struck: () => null, was: (x: string) => (x.startsWith(id) ? was : undefined) } as never);
    const model = { editSeq: scene, entities: new Map(things.map((t) => [t.id, t])), resolvedDef: (ref: string) => defs.find((d) => d.ref === ref), worldPose: () => ({ x: 4, y: 0, z: 2, s: 1, yaw: 0 }), terrain: { peek: () => 0, sample: () => 0 }, ground: () => ({ extent: [-50, -50, 50, 50] }), state: { sky: {}, water: null } };
    (globalThis as { __soulsEntity?: unknown }).__soulsEntity = { layer: { model, groundAt: () => 0 }, camera: { position: { x: 4, y: 1.6, z: 4 } }, residents: () => [], past, get worldSeconds() { return world.seconds; } };
    for (let n = 0; n < 5; n++) { world.seconds += 0.1; mock.timers.tick(100); }
    const s = (globalThis as unknown as { __edenSound: Seen }).__edenSound.state(); setV2History(null);
    return [s.heard.some((h) => h.id === `${id}0`), s.jukebox.near, things[0].state.on];
  };
  assert.deepEqual(heard(false, { on: true }), [true, true, false], 'on then, off today');
  assert.deepEqual(heard(true, { on: false }), [false, false, true], 'off then, on today');
  assert.deepEqual(heard(true, null), [false, false, true], 'not there then');
  assert.deepEqual(heard(true, undefined), [true, true, true], 'the same then');
  assert.deepEqual(heard(true, { on: false }, false), [true, true, true], 'live, with a past still kept');
});
