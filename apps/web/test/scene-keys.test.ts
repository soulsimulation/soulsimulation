// #10946: whose are left and right, and whose is a finger's move, while Broadcast runs.
import test from 'node:test';
import assert from 'node:assert/strict';
import { EDGE_PX, onSceneKeys, onSceneSwipe, sceneKey } from '../src/camera/scene-press.ts';
import { SceneRing } from '../src/camera/scene-channels.ts';
import { RING_FRESH_MS, SoulSwipe, SWIPE_MAX_MS } from '../src/touch/soul-swipe.ts';

type Fake = { tagName: string; inside?: string[]; isContentEditable?: boolean };
const el = ({ tagName, inside = [], isContentEditable = false }: Fake) => ({ tagName, isContentEditable, getAttribute: () => null, closest: (s: string) => (s.split(',').some((x) => inside.includes(x.trim())) ? {} : null) });
const BODY = el({ tagName: 'BODY' });
/** `over`: what lies over the page, as a selector names it. */
const page = (focus: ReturnType<typeof el> = BODY, over = '') => ({ activeElement: focus, body: BODY, querySelector: (q: string) => (over && q.split(',').includes(over) ? {} : null) }) as never;
const press = (code: string, more: object = {}, target: unknown = BODY) => ({ code, target, composedPath: () => [target], ctrlKey: false, metaKey: false, altKey: false, shiftKey: false, ...more }) as never;

test('left is the scene before, right the next; every other key is the camera\'s', () => {
  assert.equal(sceneKey(press('ArrowLeft'), page(), false), -1); assert.equal(sceneKey(press('ArrowRight'), page(), false), 1);
  for (const k of ['ArrowUp', 'ArrowDown', 'KeyW', 'KeyA', 'KeyS', 'KeyD', 'Enter']) assert.equal(sceneKey(press(k), page(), false), 0, k);
});
test('it counts on the picture, on a button and on the line; not in a field, a slider, a menu, a list, a dialog, Build, or with a modifier', () => {
  const at = (f: Fake, building = false, more = {}) => { const e = el(f); return sceneKey(press('ArrowRight', more, e), page(e), building); };
  assert.equal(at({ tagName: 'CANVAS' }), 1); assert.equal(at({ tagName: 'BUTTON' }), 1); assert.equal(at({ tagName: 'BUTTON', inside: ['.scene-line'] }), 1);
  for (const f of [{ tagName: 'INPUT' }, { tagName: 'TEXTAREA' }, { tagName: 'SELECT' }, { tagName: 'DIV', isContentEditable: true }, { tagName: 'INPUT', inside: ['[role=dialog]'] }, { tagName: 'BUTTON', inside: ['[role=dialog]'] }, { tagName: 'BUTTON', inside: ['[role=menu]'] }, { tagName: 'BUTTON', inside: ['[role=radiogroup]'] }, { tagName: 'DIV', inside: ['[role=slider]'] }, { tagName: 'BUTTON', inside: ['[role=tablist]'] }, { tagName: 'A' }]) assert.equal(at(f), 0, JSON.stringify(f));
  assert.equal(at({ tagName: 'CANVAS' }, true), 0, 'Build has its own arrows'); assert.equal(sceneKey(press('ArrowRight'), page(BODY, '[aria-modal="true"]'), false), 0, 'a dialog over everything');
  assert.equal(sceneKey(press('ArrowRight'), page(BODY, 'dialog[open]'), false), 0, 'the browser\'s own dialog says so itself, without aria-modal');
  for (const m of ['ctrlKey', 'metaKey', 'altKey', 'shiftKey']) assert.equal(at({ tagName: 'CANVAS' }, false, { [m]: true }), 0, m);
});
const windowWith = (doc: unknown) => Object.assign(new EventTarget(), { document: doc, innerWidth: 390 }) as unknown as Window;
test('a scene key never reaches the cameras; held down it is one press; up does reach them', () => {
  const win = windowWith(page()), steps: number[] = [], camera: string[] = [];
  const off = onSceneKeys((d) => steps.push(d), () => false, win); win.addEventListener('keydown', (e) => camera.push(e.code));
  const send = (code: string, repeat = false) => { const e = Object.assign(new Event('keydown', { cancelable: true }), { code, repeat, composedPath: () => [BODY] }); Object.defineProperty(e, 'target', { value: BODY }); win.dispatchEvent(e); return e.defaultPrevented; };
  assert.equal(send('ArrowRight'), true); send('ArrowRight', true); send('ArrowRight', true); send('ArrowUp'); assert.deepEqual(steps, [1]); assert.deepEqual(camera, ['ArrowUp']);
  off(); send('ArrowRight'); assert.deepEqual(steps, [1]); assert.deepEqual(camera, ['ArrowUp', 'ArrowRight'], 'without the line it is the camera\'s again');
  // (the line comes while a key is held already: its repeats are no press of the line's, till it is pressed anew)
  const late: number[] = [], stop = onSceneKeys((d) => late.push(d), () => false, win); send('ArrowRight', true); send('ArrowRight', true); assert.deepEqual(late, []); send('ArrowRight'); assert.deepEqual(late, [1]); stop();
});
const finger = (moves: [number, number, number][], { type = 'touch', target = 'CANVAS', second = false, from = 200 } = {}) => {
  const win = windowWith(null), steps: number[] = [], camera: number[] = []; onSceneSwipe((d) => steps.push(d), win); win.addEventListener('pointermove', () => camera.push(1));
  const send = (name: string, [x, y, at]: [number, number, number], id = 1) => { const e = Object.assign(new Event(name), { pointerId: id, pointerType: type, isPrimary: id === 1, clientX: x, clientY: y }); Object.defineProperty(e, 'timeStamp', { value: at }); Object.defineProperty(e, 'target', { value: { tagName: target } }); win.dispatchEvent(e); };
  send('pointerdown', [from, 400, 0]); if (second) send('pointerdown', [300, 400, 10], 2);
  for (const m of moves) send('pointermove', m); send('pointerup', moves.at(-1)!); return { steps, camera: camera.length };
};
test('a quick sideways flick is the next scene and never moves the camera; a drag, an upright move, two fingers and a mouse are the camera\'s', () => {
  assert.deepEqual(finger([[170, 402, 40], [120, 404, 80], [60, 405, 120]]), { steps: [1], camera: 0 }); assert.deepEqual(finger([[280, 400, 60], [340, 400, 120]]), { steps: [-1], camera: 0 });
  const slow = finger([[170, 400, 200], [120, 400, SWIPE_MAX_MS + 50], [60, 400, 900]]); assert.deepEqual(slow.steps, []); assert.ok(slow.camera >= 2);
  const up = finger([[202, 370, 40], [204, 300, 80]]); assert.deepEqual(up.steps, []); assert.ok(up.camera >= 1);
  assert.deepEqual(finger([[170, 400, 40], [60, 400, 120]], { second: true }), { steps: [], camera: 2 }); assert.deepEqual(finger([[60, 400, 120]], { type: 'mouse' }), { steps: [], camera: 1 }); assert.deepEqual(finger([[60, 400, 120]], { target: 'BUTTON' }), { steps: [], camera: 1 });
});
test('a swipe from the edge is the phone\'s own way back: it is no scene, and the cameras hear it as before', () => {
  const back: [number, number, number][] = [[100, 400, 60], [220, 400, 120]], on: [number, number, number][] = [[250, 400, 60], [120, 400, 120]];
  assert.deepEqual(finger(back, { from: EDGE_PX - 1 }), { steps: [], camera: 2 }); assert.deepEqual(finger(on, { from: 390 - EDGE_PX + 1 }), { steps: [], camera: 2 });
  assert.deepEqual(finger(back, { from: EDGE_PX }).steps, [-1]); assert.deepEqual(finger(on, { from: 390 - EDGE_PX }).steps, [1]);
});
test('the kept order: new ones join at its end, gone ones are stepped over; without `keep` Follow\'s ring is made again as before', () => {
  const s = new SceneRing(), make = () => ['a', 'b', 'c'];
  assert.equal(s.step('a', ['a', 'b', 'c'], 1, 0, make), 'b'); assert.equal(s.step('b', ['x', 'a', 'c'], 1, 1000, () => ['x', 'a', 'c']), 'c'); assert.equal(s.step('c', ['x', 'a', 'c'], 1, 2000, make), 'x');
  assert.equal(s.step('x', ['x', 'a', 'c'], 1, 2001 + RING_FRESH_MS, () => ['c', 'x', 'a']), 'a', 'made again when old');
  const f = new SoulSwipe(); assert.equal(f.step('a', ['a', 'b', 'c'], 1, 0, make), 'b'); assert.equal(f.step('b', ['a', 'b', 'x'], 1, 1000, () => ['b', 'x', 'a']), 'x');
});
