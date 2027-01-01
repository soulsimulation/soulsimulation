// #10218: one sound context for the page. The first press makes it, the soundscape and the thunder both use it, and the
// thunder's noise is worked out only where there is a storm or a bolt. A fake browser counts what is made.
import test from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';

type Play = { ctx: unknown; at: number };
const made = { contexts: 0, resumed: 0, closed: 0, thunderNoise: 0, plays: [] as Play[], /** The gains that reach the loudspeaker now. */ out: new Set<{ gain: { value: number } }>() }, tabs: { onmessage?: (e: { data: { type: string; id: string } }) => void }[] = [], listeners = new Map<string, Set<(e: unknown) => void>>(), ticks: (() => void)[] = [];
const param = () => ({ value: 0, setValueAtTime() {}, setTargetAtTime() {}, exponentialRampToValueAtTime() {}, linearRampToValueAtTime() {}, cancelScheduledValues() {} });
class FakeAudio {
  state = 'suspended'; sampleRate = 8000; currentTime = 0; destination = {};
  constructor() { made.contexts++; }
  resume() { made.resumed++; this.state = 'running'; return Promise.resolve(); }
  suspend() { this.state = 'suspended'; return Promise.resolve(); }
  close() { made.closed++; this.state = 'closed'; return Promise.resolve(); }
  node() { const n = { gain: param(), frequency: param(), Q: param(), playbackRate: param(), type: '', buffer: null as null | { length: number }, loop: false, loopStart: 0, connect: (to: unknown) => { if (to === this.destination) made.out.add(n); return to; }, disconnect: () => { made.out.delete(n); }, start: (at = 0) => { if (n.buffer?.length === this.sampleRate * 6) made.plays.push({ ctx: this, at }); }, stop() {} }; return n; }
  createGain() { return this.node(); } createAnalyser() { return this.node(); } createBiquadFilter() { return this.node(); } createOscillator() { return this.node(); } createBufferSource() { return this.node(); } createMediaElementSource() { return this.node(); }
  createBuffer(_n: number, length: number) { if (length === this.sampleRate * 6) made.thunderNoise++; const d = new Float32Array(length); return { length, getChannelData: () => d }; }
}
const on = (ev: string, f: (e: unknown) => void) => { (listeners.get(ev) ?? listeners.set(ev, new Set()).get(ev)!).add(f); }, off = (ev: string, f: (e: unknown) => void) => { listeners.get(ev)?.delete(f); };
const doc = { hidden: false, addEventListener: on, removeEventListener: off, querySelector: () => null, createElement: () => ({ play: () => Promise.resolve(), pause() {}, load() {}, addEventListener() {}, removeEventListener() {}, removeAttribute() {} }) };
for (const [name, value] of Object.entries({ window: globalThis, document: doc, addEventListener: on, removeEventListener: off, AudioContext: FakeAudio, BroadcastChannel: class { constructor() { tabs.push(this as (typeof tabs)[number]); } postMessage() {} close() {} }, setInterval: (f: () => void) => { ticks.push(f); return 0; } })) Object.defineProperty(globalThis, name, { configurable: true, writable: true, value });
const press = async (ev = 'pointerdown') => { for (const f of [...listeners.get(ev) ?? []]) f({ type: ev }); for (let i = 0; i < 1000 && !(globalThis as { __edenSound?: unknown }).__edenSound; i++) await new Promise((r) => setTimeout(r, 10)); };

await import('../gen-mesh/sound-start.ts'); // as the page does (gen-mesh/index.ts)
const { WorldLightning } = await import('./WorldLightning.ts');
const world = (weather: object) => ({ active: true, groundAt: () => 0, model: { state: { weather }, seed: 'a', ground: () => ({ extent: [-200, -200, 200, 200] }) } });
const camera = new THREE.PerspectiveCamera(), strike = (tick: number) => ({ kind: 'clear', strike: { x: 40, z: 30, n: 1, tick } });

test('the first press makes one context, which the soundscape takes too, and no thunder in fair weather', async () => {
  const layer = world({ kind: 'clear' }), sky = new WorldLightning(layer); for (let t = 0; t < 5; t++) sky.update(t, camera, 0.016);
  assert.equal(made.contexts, 0, 'nothing before a press');
  await press(); await press('keydown'); await press('click');
  assert.ok((globalThis as { __edenSound?: { state(): { ctx: string } } }).__edenSound, 'the soundscape has loaded'); assert.equal((globalThis as { __edenSound?: { state(): { ctx: string } } }).__edenSound!.state().ctx, 'running');
  for (let t = 5; t < 50; t++) sky.update(t, camera, 0.016);
  assert.equal(made.contexts, 1); assert.equal(made.thunderNoise, 0); assert.deepEqual({ audio: sky.inspect().audio, noise: sky.inspect().noise }, { audio: 'running', noise: false }); sky.dispose();
});

test('a bolt out of fair weather is heard after a press, on the same context, and its noise is made once', () => {
  const layer = world({ kind: 'clear' }), sky = new WorldLightning(layer); sky.update(100, camera, 0.016); assert.equal(made.thunderNoise, 0);
  layer.model.state.weather = strike(105); sky.update(110, camera, 0.016); assert.equal(sky.inspect().last[0].sound, 'scheduled'); assert.ok(made.plays.length >= 2, 'a crack and a rumble');
  layer.model.state.weather = strike(115); sky.update(120, camera, 0.016); assert.equal(sky.inspect().heard, 2); assert.equal(made.thunderNoise, 1); assert.equal(made.contexts, 1); assert.equal(new Set(made.plays.map((p) => p.ctx)).size, 1);
  assert.ok(made.plays.every((p) => Math.abs(p.at - 50 / 343) < 0.05), 'after the way it has to go');
  sky.dispose(); assert.equal(made.closed, 0, 'the page\'s context stays open when a world is left');
});

test('a storm has its noise ready before its first bolt', () => {
  const was = made.thunderNoise, sky = new WorldLightning(world({ kind: 'storm', intensity: 1, until: 1e9 })); sky.update(10, camera, 0.016);
  assert.equal(sky.inspect().heard, 0); assert.equal(made.thunderNoise, was + 1); sky.update(11, camera, 0.016); assert.equal(made.thunderNoise, was + 1); sky.dispose();
});

test('when another tab takes the sound, thunder under way ends there and does not come late; the next bolt is heard again', () => {
  const layer = world({ kind: 'clear' }), sky = new WorldLightning(layer), thunder = () => [...made.out].filter((n) => n.gain.value === 0.8).length, ctx = () => (globalThis as { __edenSound?: { state(): { ctx: string } } }).__edenSound!.state().ctx; sky.update(200, camera, 0.016);
  layer.model.state.weather = strike(205); sky.update(210, camera, 0.016); assert.equal(sky.inspect().last.at(-1)!.sound, 'scheduled'); assert.equal(thunder(), 1);
  for (const t of tabs) t.onmessage?.({ data: { type: 'claim', id: 'another tab' } });
  assert.equal(ctx(), 'suspended', 'the soundscape puts the page\'s context to sleep'); assert.equal(thunder(), 0, 'what was still to roll is cut off');
  layer.model.state.weather = strike(215); sky.update(220, camera, 0.016); assert.equal(sky.inspect().last.at(-1)!.sound, 'muted');
  for (const f of listeners.get('focus') ?? []) f({ type: 'focus' }); assert.equal(ctx(), 'running'); assert.equal(thunder(), 0, 'nothing comes late');
  layer.model.state.weather = strike(225); sky.update(230, camera, 0.016); assert.equal(sky.inspect().last.at(-1)!.sound, 'scheduled'); assert.equal(thunder(), 1); sky.dispose(); assert.equal(thunder(), 0);
});
