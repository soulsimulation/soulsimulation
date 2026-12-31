// A click on a thing or a sign opens a card that says what it is and what it says: the pick (WorldHover), the copies drawn as
// one mesh (EntityInstancer), the card's words (thing-facts.ts) and the card (ThingCard.tsx).
import test from 'node:test';
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import * as THREE from 'three';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { EntityInstancer } from '../src/drawing/EntityInstancer.ts';
import { MotionInstancer } from '../src/drawing/MotionInstancer.ts';
import { WorldHover, type HoverTarget } from '../src/hud/WorldHover.ts';
import { CLICK_PIVOT_DELAY_MS, WorldRtsCamera } from '../src/camera/WorldRtsCamera.ts';
import { WorldTouchFree } from '../src/touch/WorldTouchFree.ts';
import { showThingIn, type Panel } from '../src/hud/thing-panel.ts';
import { ThingCard } from '../src/hud/ThingCard.tsx';
import { InstanceOrder, drawOrder } from '../src/drawing/InstanceOrder.ts';
import { forgetText, showWords } from '../src/gen-mesh/kits/slide.ts';
import { CreatorKinds } from '../src/v2-engine/creator-kinds.ts';
import { entityId } from '../src/v2-engine/entity-id.ts';
import { kindCard, type KindCard } from '../src/v2-engine/kind-card.ts';
import { cutWords, plainLines, thingFacts, thingName, thingNode, thingTarget, type DrawnThing, type ThingNode } from '../src/v2-engine/thing-facts.ts';

const KINDS = new URL('../../../content/kinds/', import.meta.url), CARDS: Record<string, KindCard> = {};
for (const family of readdirSync(KINDS)) for (const f of readdirSync(new URL(`${family}/`, KINDS))) {
  if (!f.endsWith('.json')) continue;
  const e = JSON.parse(readFileSync(new URL(`${family}/${f}`, KINDS), 'utf8')), c = e.owner === 'thing' ? kindCard(e) : null;
  if (c) CARDS[e.kind] = c;
}
const none = () => null;
const node = (id: string, kind: string, more: Partial<ThingNode> = {}): ThingNode => ({ id, kind, parent: 'land', pos: [0, 0, 0], rot: [1, 0, 0, 0], ...more });
const world = (...things: ThingNode[]) => new Map<string, ThingNode>([node('root', 'souls:world@1', { parent: null }), node('land', 'eden:ground@1', { parent: 'root' }), ...things].map((n) => [n.id, n]));
const facts = (n: ThingNode, drawn: DrawnThing | null = null, own: (kind: string) => KindCard | null = none) => thingFacts(n.origin ?? entityId(n.id), CARDS, world(n), drawn, own);

// --- The pick -------------------------------------------------------------------------------------------------------------
const part = () => ({ setAttribute() {}, addEventListener() {}, removeEventListener() {}, append() {}, remove() {}, style: {}, hidden: true, className: '' });
/** A page with things of the stream by id, looked at straight down the z axis from `eye`. */
function page(t: { after(f: () => void): void }, root: THREE.Object3D, things: Record<string, [number, number, number]>, o: { souls?: string[]; copy?: EntityInstancer; eye?: [number, number, number] } = {}) {
  const g = globalThis as { document?: unknown }, before = g.document; g.document = { createElement: part }; t.after(() => { g.document = before; });
  const canvas = { ...part(), parentElement: part(), getBoundingClientRect: () => ({ left: 0, top: 0, width: 1000, height: 1000 }) } as unknown as HTMLCanvasElement;
  const camera = new THREE.PerspectiveCamera(50, 1, 0.1, 500); camera.position.set(...(o.eye ?? [0, 1, 10])); camera.updateMatrixWorld(true); root.updateMatrixWorld(true);
  const hover = new WorldHover(canvas, camera, { scene: () => root, roots: () => [root], places: () => [], available: () => true, inspect() {}, copy: o.copy ? (m, i) => o.copy!.copyAt(m, i) : undefined,
    entity: (id) => (o.souls?.includes(id) ? { kind: 'soul', id, name: id, point: new THREE.Vector3() } : things[id] ? { kind: 'object', id, name: id, point: new THREE.Vector3(...things[id]), card: true } : null) });
  /** What is under a point of the world. */
  const at = (x: number, y: number, z: number): HoverTarget | null => { camera.updateMatrixWorld(true); const p = new THREE.Vector3(x, y, z).project(camera); return hover.pick((p.x + 1) * 500, (1 - p.y) * 500); };
  return { at, camera };
}
const mat = (o: THREE.MeshBasicMaterialParameters = {}) => new THREE.MeshBasicMaterial({ side: THREE.DoubleSide, ...o });
const box = (name: string, x: number, y: number, z: number, size: [number, number, number], m = mat()) => { const b = new THREE.Mesh(new THREE.BoxGeometry(...size), m); b.position.set(x, y, z); b.userData.entity = name; return b; };
/** A chair of two parts, a seat and a back, both off its own point. */
function chair() { const g = new THREE.Group(), a = new THREE.Mesh(new THREE.BoxGeometry(0.5, 0.1, 0.5), mat()), b = new THREE.Mesh(new THREE.BoxGeometry(0.5, 0.6, 0.1), mat({ color: '#333' })); a.position.y = 0.45; b.position.set(0, 0.8, -0.2); g.add(a, b); return g; }

test('a chair among copies drawn together answers as itself, by either part, after one is taken away and one set down', (t) => {
  const copies = new EntityInstancer(), root = new THREE.Group(), at: Record<string, [number, number, number]> = {}; root.add(copies.group);
  copies.ensure('chair', chair()); copies.ensure('stool', chair());
  const set = (id: string, x: number, key = 'chair') => { at[id] = [x, 0, 0]; copies.set(key, id, new THREE.Vector3(x, 0, 0), 0, 1); };
  for (let i = 0; i < 12; i++) set(`e_chair${i}`, i - 6);   // more than a pool's first eight: its meshes are made again
  set('e_stool', 8, 'stool');
  const { at: under } = page(t, root, at, { copy: copies, eye: [0, 3, 12] });
  for (const id of Object.keys(at)) for (const y of [0.5, 1]) { const hit = under(at[id][0], y, y === 0.5 ? 0.2 : -0.15); assert.equal(hit?.id, id, `${id} at ${y}`); assert.equal(hit!.markerPoint!.x, at[id][0]); assert.ok(Math.abs(hit!.radius - Math.hypot(0.5, 0.7, 0.5) / 2) < 0.01, 'the size of the whole chair, not of the part or the pool'); }
  copies.remove('chair', 'e_chair3'); set('e_new', 9); copies.updateBounds(); // as before each frame
  assert.equal(under(-3, 0.5, 0.2), null, 'taken away'); assert.equal(under(9, 0.5, 0.2)?.id, 'e_new'); assert.equal(under(-2, 0.5, 0.2)?.id, 'e_chair4');
});

test('copies the look draws back to front, each in another place of the mesh than its own, still answer as themselves', (t) => {
  const copies = new EntityInstancer(), root = new THREE.Group(), at: Record<string, [number, number, number]> = {}, proto = chair(), seen = (proto.children[0] as THREE.Mesh).material as THREE.Material; root.add(copies.group);
  drawOrder.make = (n) => new InstanceOrder(n); drawOrder.materials.add(seen); t.after(() => { drawOrder.materials.clear(); drawOrder.make = null; });
  copies.ensure('chair', proto);
  for (let i = 0; i < 5; i++) { at[`e_chair${i}`] = [i - 2, 0, -i]; copies.set('chair', `e_chair${i}`, new THREE.Vector3(i - 2, 0, -i), 0, 1); }
  drawOrder.eye.set(0, 3, 12); copies.updateBounds();
  const pool = [...copies.placed()][0], places = [...pool.slots.values()].map((_, i) => copies.copyAt(pool.meshes[0], i)?.id);
  assert.notDeepEqual(places, [...pool.slots.keys()], 'the order did change'); assert.deepEqual([...places].sort(), [...pool.slots.keys()].sort());
  const { at: under } = page(t, root, at, { copy: copies, eye: [0, 3, 12] });
  for (const [id, p] of Object.entries(at)) assert.equal(under(p[0], 0.5, p[2] + 0.2)?.id, id);
  assert.equal(copies.copyAt(new THREE.Mesh(), 0), null); assert.equal(copies.copyAt(pool.meshes[0], 7), null, 'an empty place');
});

test('a thing that moves, drawn again by the motion pools in the same place, answers whichever of the two the ray names first', (t) => {
  for (const poolsFirst of [true, false]) {
    const pools = new MotionInstancer(), root = new THREE.Group(), punt = new THREE.Group(), wall = new THREE.Mesh(new THREE.BoxGeometry(1, 2, 0.1), mat());
    punt.name = 'e_punt0'; punt.position.set(1, 0.5, 0); punt.add(new THREE.Mesh(new THREE.BoxGeometry(1, 1, 1), mat())); wall.position.set(-3, 1, 3);
    root.add(...(poolsFirst ? [pools.group, punt] : [punt, pools.group]), wall, box('e_statue', -4, 1, 0, [1, 2, 1])); assert.equal(pools.track(punt), 1); pools.sync();
    const { at } = page(t, root, { e_punt0: [1, 0, 0], e_statue: [-4, 0, 0] });
    assert.equal(at(1, 0.5, 0.5)?.id, 'e_punt0', `pools first: ${poolsFirst}`); assert.equal(at(-3, 1, 3), null, 'a nameless wall still hides what is behind it');
  }
});

test('glass does not keep a click from the Soul or the thing behind it; with nothing behind, the glass itself answers', (t) => {
  const root = new THREE.Group(), glass = mat({ transparent: true, opacity: 0.2 });
  root.add(box('e_dome', 0, 1, 2, [6, 3, 0.05], glass), box('e_statue', 1, 1, 0, [0.6, 2, 0.6]), box('soul-ash', -1, 1, 0, [0.6, 2, 0.6]));
  const { at } = page(t, root, { e_dome: [0, 0, 2], e_statue: [1, 0, 0] }, { souls: ['soul-ash'] });
  assert.equal(at(1, 1, 0.3)?.id, 'e_statue'); assert.equal(at(-1, 1, 0.3)?.id, 'soul-ash'); assert.equal(at(0, 1, 2)?.id, 'e_dome');
});

test('inside a house its walls are only what is round you; what stands in it answers; outside, the house does', (t) => {
  const root = new THREE.Group(), house = new THREE.Mesh(new THREE.BoxGeometry(8, 4, 8), mat()); house.position.y = 2; house.userData.entity = 'e_house';
  root.add(house, box('e_table', 0, 0.8, 0, [1, 0.4, 1]));
  const things = { e_house: [0, 0, 0], e_table: [0, 0, 0] } as Record<string, [number, number, number]>, { at, camera } = page(t, root, things, { eye: [0, 1.6, 3] });
  assert.equal(at(3, 2, -4), null); assert.equal(at(0, 0.8, 0.5)?.id, 'e_table');
  camera.position.set(0, 1.6, 30); assert.equal(at(0, 1, 4)?.id, 'e_house');
});

/** A page with a house, its camera, its touch gestures and a card that covers the whole view once it is open (a phone's sheet
 *  under a thumb): what it covers never reaches the canvas. `up` is what LiveWorld does as a click ends. */
function clicks(t: { after(f: () => void): void }) {
  const g = globalThis as { document?: unknown }, before = g.document; g.document = { createElement: part };
  const win = new EventTarget(), doc = Object.assign(new EventTarget(), { defaultView: win, activeElement: null, hidden: false, querySelector: () => null });
  const canvas = Object.assign(new EventTarget(), { ownerDocument: doc, style: {}, parentElement: part(), focus() {}, setPointerCapture() {}, hasPointerCapture: () => false, getBoundingClientRect: () => ({ left: 0, top: 0, width: 400, height: 800 }) }) as unknown as HTMLCanvasElement;
  const scene = new THREE.Scene(); scene.add(new THREE.Mesh(new THREE.PlaneGeometry(400, 400).rotateX(-Math.PI / 2), mat()), box('e_house', 0, 3, 0, [8, 6, 8])); scene.updateMatrixWorld(true);
  const camera = new THREE.PerspectiveCamera(50, 0.5, 0.1, 2000), controls = Object.assign(new THREE.EventDispatcher(), { target: new THREE.Vector3(0, 0, 0), maxPolarAngle: Math.PI });
  camera.position.set(0, 25, 60); camera.lookAt(controls.target); camera.updateMatrixWorld(true);
  const rts = new WorldRtsCamera(canvas, camera, { controls: () => controls as never, mode: () => 'manual', takeOver() {}, scene: () => scene, pickRoots: () => [scene], extent: () => null, home() {} });
  const touch = new WorldTouchFree(canvas, { ownerDocument: doc } as unknown as HTMLElement, { camera: rts, free: () => true, soulAt: () => false }), opened: string[] = [];
  const hover = new WorldHover(canvas, camera, { scene: () => scene, roots: () => [scene], places: () => [], available: () => true, inspect: (x) => { opened.push(x.id); }, entity: (id) => (id === 'e_house' ? { kind: 'object', id, name: 'House', point: new THREE.Vector3(), card: true } : null) });
  t.after(() => { hover.dispose(); rts.dispose(); g.document = before; });
  let flights = 0, finger = 0; for (const f of ['flyTo', 'flyToShot'] as const) { const was = rts[f].bind(rts) as (...a: unknown[]) => void; (rts as unknown as Record<string, unknown>)[f] = (...a: unknown[]) => { flights++; was(...a); }; }
  const fire = (type: string, e: object) => { if (opened.length) return; const make = () => Object.assign(new Event(type, { cancelable: true }), { clientX: 200, clientY: 380, button: 0, buttons: 0, ...e }); canvas.dispatchEvent(make()); if (type !== 'dblclick') doc.dispatchEvent(make()); };
  const press = (pointerType: 'mouse' | 'touch') => {
    const e = { pointerType, pointerId: pointerType === 'touch' ? ++finger : 1, isPrimary: true }; fire('pointerdown', e); if (opened.length) return;
    if (!touch.consumed(e.pointerId)) { const x = hover.pick(200, 380); assert.equal(x?.id, 'e_house'); hover.click(x!); rts.clickPivot({ clientX: 200, clientY: 380, pointerType }); }
    fire('pointerup', e);
  };
  return { press, fire, opened, flights: () => flights };
}
const wait = (ms: number) => new Promise((r) => setTimeout(r, ms));

test('one click or tap on a thing opens its card, once the time for a second one is over', async (t) => {
  for (const by of ['mouse', 'touch'] as const) { const p = clicks(t); p.press(by); assert.deepEqual(p.opened, [], 'not at once'); await wait(CLICK_PIVOT_DELAY_MS + 40); assert.deepEqual(p.opened, ['e_house'], by); assert.equal(p.flights(), 0); }
});

test('a double-click on a computer and a double-tap on a phone fly there as before, and leave no card open', async (t) => {
  const computer = clicks(t); computer.press('mouse'); await wait(80); computer.press('mouse'); computer.fire('dblclick', {}); assert.equal(computer.flights(), 1);
  const phone = clicks(t); phone.press('touch'); await wait(80); phone.press('touch'); assert.equal(phone.flights(), 1);
  await wait(CLICK_PIVOT_DELAY_MS + 40); assert.deepEqual([computer.opened, phone.opened], [[], []]);
});

test('the mouse passing over shows the name and ring of a chair, of a sign and of what can be used, not of a house; a click finds all', (t) => {
  const g = globalThis as { document?: unknown }, before = g.document; g.document = { createElement: part }; t.after(() => { g.document = before; });
  const canvas = Object.assign(new EventTarget(), { style: {}, parentElement: part(), getBoundingClientRect: () => ({ left: 0, top: 0, width: 1000, height: 1000 }) }) as unknown as HTMLCanvasElement, camera = new THREE.PerspectiveCamera(50, 1, 0.1, 500); camera.position.set(0, 0, 30); camera.updateMatrixWorld(true);
  const root = new THREE.Group(), marked = new Set(['e_sign', 'e_stage']); root.add(box('e_house', -6, 0, 0, [4, 4, 4]), box('e_sign', 0, 0, 0, [5, 3, 0.2]), box('e_stage', 6, 0, 0, [5, 1, 5]), box('e_chair', 0, 6, 0, [0.6, 1, 0.6])); root.updateMatrixWorld(true);
  const hover = new WorldHover(canvas, camera, { scene: () => root, roots: () => [root], places: () => [], available: () => true, inspect() {}, entity: (id) => (id.startsWith('e_') ? { kind: 'object', id, name: id, point: new THREE.Vector3(), card: true, marked: marked.has(id) } : null) });
  let now = 0; for (const o of [...root.children]) {
    const p = o.position.clone().project(camera), e = { clientX: (p.x + 1) * 500, clientY: (1 - p.y) * 500, buttons: 0 }, id = o.userData.entity as string; assert.equal(hover.pick(e.clientX, e.clientY)?.id, id);
    canvas.dispatchEvent(Object.assign(new Event('pointermove'), e)); for (let i = 0; i < 50; i++) hover.update((now += 40)); assert.equal(hover.marker.visible, id !== 'e_house', id);
  }
  hover.dispose();
  const w = world(node('n1', 'eden:stage@1'), node('n2', 'core:x@1', { fields: { 27: 'eden:swings@2' } }), node('n3', 'eden:house@1')), places = { 'eden:stage': [1], 'eden:swings': [1] };
  assert.deepEqual(['n1', 'n2', 'n3'].map((n) => thingTarget(entityId(n), w, null, places)!.marked), [true, true, false]);
  assert.equal(thingTarget(entityId('n3'), w, { def: { form: 'point', tags: ['banner', 'sign-text'] } }, places)!.marked, true, 'a sign as it is drawn'); assert.equal(thingTarget(entityId('n3'), w, { def: { form: 'path' } }, places), null, 'a road');
});

test('a thing\'s card gives the Soul\'s card its place back, and leaves the account tools alone', () => {
  const shut: Panel = { tab: 'watch', open: false, thing: null, over: false }, soul = { ...shut, open: true }, on = showThingIn(soul, 'e_1', true);
  assert.deepEqual(on, { tab: 'watch', open: true, thing: 'e_1', over: true }); assert.deepEqual(showThingIn(showThingIn(on, 'e_2', true), null, true), soul, 'also after a second thing');
  assert.deepEqual(showThingIn(on, null, false), shut, 'the Soul is no longer chosen'); assert.deepEqual(showThingIn(showThingIn(shut, 'e_1', true), null, true), shut, 'a followed Soul whose card was shut');
  const account = { ...soul, tab: 'my soul' }; assert.equal(showThingIn(account, 'e_1', true), account); const later = { ...on, tab: 'my soul' }; assert.equal(showThingIn(later, null, true), later, 'opened over a thing\'s card: a click on nothing leaves them open'); assert.equal(showThingIn(soul, null, true), soul);
});

// --- What the card says ---------------------------------------------------------------------------------------------------
test('a chair, a bench and a sign say what they are by the kind they borrow, never by the import\'s own names', () => {
  const chairs = facts(node('n1', 'core:mars-field-chair-2@ab', { origin: 'e_0011aabb', placeName: 'dining-chair-3', fields: { 27: 'eden:chair@cd' } }))!;
  assert.equal(chairs.name, 'Chair'); assert.equal(chairs.card, CARDS['eden:chair'][0]); assert.equal(chairs.words, undefined);
  const sign = facts(node('n2', 'core:signpost@ab', { origin: 'e_0011aabc', what: 'signpost-4', aliases: 'signpost-4', fields: { 27: 'eden:signpost' }, texts: { 28: 'Commons\nLibrary | Pond' } }))!;
  assert.equal(sign.card, CARDS['eden:signpost'][0]); assert.equal(sign.what, undefined, 'its own import name says nothing'); assert.equal(sign.words, 'Commons\nLibrary\nPond');
  for (const f of [chairs, sign]) assert.doesNotMatch(JSON.stringify(f), /dining-chair|signpost-4|core|@/);
  assert.equal(thingName(node('n', 'core:lm-panel-forest-illustration@1')), 'Panel forest illustration');
  assert.ok([...thingName(node('n', 'eden:chair@1', { placeName: 'very '.repeat(90), creatorNamed: true }))].length <= 121, 'a name is cut');
});

test('every content kind that is a thing has its line, and no letter or closed book gives its words away', () => {
  assert.ok(Object.keys(CARDS).length >= 480); for (const [k, c] of Object.entries(CARDS)) assert.ok(c[0].length <= 80, k);
  for (const k of ['eden:letter', 'eden:sealed_letter', 'eden:book', 'eden:journal_entry', 'eden:lecture']) assert.equal(CARDS[k]?.length ?? 1, 1, `${k} keeps its words`);
  assert.equal(facts(node('n1', 'eden:sealed_letter@1', { texts: { 28: 'Meet me at the pond.' } }))!.words, undefined);
});

test('a creator\'s own names and words come first; a kind of theirs says only what its own definition says', () => {
  const named = facts(node('n1', 'eden:chair@1', { placeName: 'Ada\u202e’s \n chair', creatorNamed: true, what: 'She reads here in the evening.' }))!;
  assert.equal(named.name, 'Ada’s chair'); assert.equal(named.what, 'She reads here in the evening.');
  assert.deepEqual(facts(node('n2', 'mine:moon_gate@77aa')), { id: entityId('n2'), name: 'Moon gate' }, 'no line in the library, none made up');
  const kinds = new CreatorKinds(), kind = 'mine:moon_gate@77aabbccddee0011', said = (e: object) => new TextEncoder().encode(JSON.stringify({ format: 'souls-entry/1', kind: 'mine:moon_gate', geometry: { bounds_mm: [1000, 2000, 300] }, ...e }));
  kinds.apply([{ id: 'def-1', kind: 'souls:kind@1', parent: 'root', defines: kind, entry: said({ text: { card: 'A round gate: walk through it at night.' } }) }], []);
  const own = (k: string) => { const b = kinds.entryOf(k); return b ? kindCard(JSON.parse(new TextDecoder().decode(b))) : null; };
  assert.equal(facts(node('n3', kind), null, own)!.card, 'A round gate: walk through it at night.'); assert.equal(own('mine:other@1'), null);
});

test('a sign\'s words: the stream\'s in full, what a screen shows now, else those its model is drawn with, none once wiped', () => {
  const long = Array.from({ length: 30 }, (_, i) => `Line ${i} of the menu`).join('\n'), board = node('b1', 'eden:chalkboard@1', { texts: { 28: long } });
  assert.equal(facts(board)!.words, long, 'all of it, though the board itself draws only a few lines');
  const printed: DrawnThing = { state: { text: '' }, def: { components: { sign: { lines: ['NOTICES', 'Market on Friday'] } } } };
  assert.equal(facts(node('b2', 'eden:pin_board@1'), printed)!.words, 'NOTICES\nMarket on Friday');
  assert.equal(facts(node('b3', 'eden:chalkboard@1'), { ...printed, state: { text: '', blank: true } })!.words, undefined, 'wiped');
  const tv = node('tv', 'eden:television@1', { texts: { 29: 'its own' } }), id = entityId('tv'); showWords(id, 'follows.slide', 'Tides\nTwice a day'); assert.equal(facts(tv)!.words, 'Tides\nTwice a day'); forgetText(id); assert.equal(facts(tv)!.words, 'its own');
  showWords(id, 'follows.slide', null); assert.equal(facts(tv)!.words, undefined, 'dark: not its own old words'); forgetText(id);
  const b2 = entityId('b2'); showWords(b2, 'words', null); assert.equal(thingFacts(b2, { 'eden:pin_board': ['A board.', ['words', 28]] }, world(node('b2', 'eden:pin_board@1')), printed, none)!.words, 'NOTICES\nMarket on Friday', 'a painted sign shows its print, whatever its empty field says'); forgetText(b2);
  assert.equal(facts(node('f1', 'eden:picture_frame@1', { texts: { 28: '/v1/media/1.webp', 29: 'The pond', 30: 'Ivo' } }))!.words, 'The pond\nIvo', 'an address is no words');
  const set = '　🟡\n🟡🟤🟡\n　🟩'; assert.equal(facts(node('p1', 'eden:chair@1'), { state: { text: set } })!.words, set, 'a drawing keeps the spaces that make it one');
});

test('no card for a body, a frame, an area, the ground, something gone or an id that is no entity\'s; one that comes later is found', () => {
  const n = [node('s', 'eden:humanoid@1', { soul: 'soul-1' }), node('r', 'eden:room@1'), node('a', 'eden:lawn@1', { outline: [[0, 0], [1, 0], [1, 1]] }), node('g', 'eden:chair@1', { gone: true }), node('c', 'eden:chair@1')], w = world(...n);
  for (const x of n.slice(0, 4)) assert.equal(thingNode(entityId(x.id), w), null, x.id);
  assert.equal(thingNode(entityId('c'), w)?.id, 'c'); assert.equal(thingNode('Mesh_12', w), null); assert.equal(thingNode(entityId('c'), null), null);
  w.set('late', node('late', 'eden:chair@1')); assert.equal(thingNode(entityId('late'), w)?.id, 'late'); w.delete('late'); assert.equal(thingNode(entityId('late'), w), null);
});

test('a kind\'s line has the key its entry names; a face says what it shows and keeps the rest of its thing\'s words', () => {
  const text = (n: number) => ({ n, type: 'text', audience: { rule: 'everyone' } }), state = { question: text(28), answer: text(29), hidden: { ...text(30), audience: { rule: 'linked', link: 'x' } } };
  const quiz = (faces: unknown[]) => ({ card: { text: 'about' }, text: { about: 'A quiz sign.' }, state, looks: { shape: { tags: ['sign'], faces } } });
  assert.deepEqual(kindCard(quiz([{ shows: 'question' }])), ['A quiz sign.', ['question', 28]]);
  assert.deepEqual(kindCard(quiz([])), ['A quiz sign.', ['question', 28], ['answer', 29]], 'no face: a sign\'s words, but never one that is not for everyone');
  assert.deepEqual(kindCard({ ...quiz([{ shows: 'question' }]), text: {} }), ['', ['question', 28]], 'no line: its words still'); assert.equal(kindCard({ text: { about: 'x' } }), null);
});

test('marks nobody sees are taken out of people\'s words, the emoji\'s own stay', () => {
  assert.equal(plainLines('a\u061cb\u00adc\u2060\u2064d\u{e0041}e\u202ef\u200bg\u3164h\u0007'), 'abcdefgh'); assert.equal(plainLines('I ❤️ it'), 'I ❤️ it');
});

// --- The card -------------------------------------------------------------------------------------------------------------
const card = (f: Partial<ReturnType<typeof thingFacts>>, past = false) => renderToStaticMarkup(createElement(ThingCard, { id: 'e_1', past, read: () => ({ id: 'e_1', name: 'Notice board', ...f }) }));
test('the card shows a creator\'s words as plain text, never as markup or a link, and long ones cut with More', () => {
  const html = card({ name: '<b>Board</b>', card: 'A board.', what: '<img src=x onerror=alert(1)>', words: 'See https://example.org\n<a href="https://example.org">here</a>' });
  assert.doesNotMatch(html, /<a |<img|<b>/); assert.match(html, /&lt;a href=/); assert.match(html, /class="soul-card thing-card world-object-info"/); assert.match(html, /It says</); assert.doesNotMatch(html, /More/);
  assert.match(card({ card: 'line '.repeat(400) }), /…<\/p><button/, 'a creator\'s own kind may say much');
  const long = 'word '.repeat(200).trim(), cut = card({ words: long }); assert.match(cut, /aria-expanded="false">More<\/button>/); assert.ok(cut.length < 900);
  assert.match(card({ words: 'Closed' }, true), /It says now/); assert.equal(renderToStaticMarkup(createElement(ThingCard, { id: 'e_1', read: () => null })), '');
});
test('long words are cut at a word and at a number of lines, never inside a character', () => {
  assert.equal(cutWords('short'), null); assert.equal(cutWords('one two three', 9), 'one two…'); assert.equal(cutWords('a\nb\nc', 99, 2), 'a\nb…');
  assert.equal(cutWords('🌕'.repeat(10), 4), '🌕🌕🌕🌕…');
});
