// #11104: from Broadcast to Free, the lens of the shot that was on stayed for good. Here the page's own lines run, taken
// from the source: the frame in which Broadcast sets the lens, and the ones after the viewer took the camera.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { freeLens } from './free-lens.ts';

const source = readFileSync(new URL('../world/LiveWorld.tsx', import.meta.url), 'utf8');
const start = source.indexOf("if (context.current.cameraMode === 'broadcast' && !(earlyWanted"), end = source.indexOf('refreshCameraGround();', start);
const own = source.split('\n').find((l) => l.includes('ownLens(logicalFov'))!;
const lines = stripTypeScriptTypes(own + '\n' + source.slice(start, end));

type Shot = { pose: { position: number[]; target: number[]; fov: number } };
/** The lens of every frame: `modes` says who has the camera in each, Broadcast filming with `filmed` degrees. */
function drawn(filmed: number, modes: readonly string[], { still = false, real = 1 / 60, track = null as number | null, hand = (_frame: number): boolean => false } = {}): number[] {
  const rts = { inHand: false }, context = { current: { cameraMode: '' } }, v = { fromArray() {} };
  const shot: Shot = { pose: { position: [0, 0, 0], target: [0, 0, 0], fov: filmed } };
  const page = new Function('context', 'broadcast', 'camera', 'controls', 'renderer', 'shotTrack', 'shotPoseNow', 'freeLens', 'real', 'reducedMotionQuery', 'rts',
    `let logicalFov=45;const ownLens=freeLens(),earlyWanted=false,firstLivePending=false,arrivalPending=null,at={},records={},base={},dt=0,area=null,now=0,step=0,cameraLog=null,past={current:null},shotNamed=null;
     const visualObstructionRoots=()=>[];return()=>{${lines};return logicalFov;};`);
  const frame = page(context, { sample: () => shot }, { position: v, up: { set() {} }, lookAt() {} }, { target: v }, { domElement: { dataset: {} } },
    track === null ? null : { move: 'test' }, () => ({ position: [0, 0, 0], target: [0, 0, 0], fov: track }), freeLens, real, { matches: still }, rts) as () => number;
  return modes.map((mode, i) => { context.current.cameraMode = mode; rts.inHand = hand(i); return frame(); });
}
const frames = (mode: string, n: number) => Array<string>(n).fill(mode);

for (const filmed of [34, 72]) test(`from a ${filmed} degree shot to Free: 45 degrees within a second, without a jump`, () => {
  const lens = drawn(filmed, [...frames('broadcast', 3), ...frames('manual', 90)]);
  assert.deepEqual(lens.slice(0, 3), [filmed, filmed, filmed], "Broadcast keeps its own lens");
  assert.equal(lens[3 + 60], 45); assert.equal(lens.at(-1), 45);
  const steps = lens.slice(1).map((x, i) => x - lens[i]);
  assert.ok(Math.max(...steps.map(Math.abs)) < 1, `the greatest step of a frame: ${Math.max(...steps.map(Math.abs)).toFixed(2)} degrees`);
  assert.ok(Math.abs(steps[2]) < .05, 'it begins gently');
  assert.ok(steps.every((d) => d * (45 - filmed) >= 0), 'it goes one way, never past the end');
});

test('back to Broadcast in the middle of it: its lens at once, and the next way back starts from there', () => {
  const lens = drawn(72, [...frames('broadcast', 1), ...frames('manual', 20), ...frames('broadcast', 1), ...frames('manual', 1), ...frames('manual', 60)]);
  assert.equal(lens[21], 72); assert.ok(lens[22] > 71.9); assert.equal(lens.at(-1), 45);
});

test('Follow, and a camera a shot plans, keep the lens they have; with reduced motion Free has its own at once', () => {
  assert.deepEqual(drawn(34, ['broadcast', 'follow', 'follow']), [34, 34, 34]);
  assert.deepEqual(drawn(34, ['manual', 'manual'], { track: 20 }), [20, 20]);
  assert.deepEqual(drawn(34, ['broadcast', 'manual'], { still: true }), [34, 45]);
});

test('Follow chosen on the way back has the whole 45 at once, before it frames its first picture', () => {
  assert.equal(drawn(34, [...frames('broadcast', 1), ...frames('manual', 20), 'follow'])[21], 45);
  assert.equal(drawn(34, [...frames('broadcast', 1), ...frames('manual', 5), 'follow'], { hand: (i) => i < 6 })[6], 45, 'out of a drag too');
  assert.ok(source.indexOf(own) < source.indexOf('newFollow.frame('));
});

test('with reduced motion too the lens waits for the hand', () => {
  assert.deepEqual(drawn(34, ['broadcast', 'manual', 'manual', 'manual'], { still: true, hand: (i) => i === 1 || i === 2 }), [34, 34, 34, 45]);
});

test('the hand wins: the lens stays while the viewer drags or zooms, and goes back gently once they let go', () => {
  // taken over by a drag of half a second; then a wheel step in the middle of the way back
  const lens = drawn(34, [...frames('broadcast', 1), ...frames('manual', 130)], { hand: (i) => (i > 0 && i <= 30) || (i > 50 && i <= 65) });
  assert.ok(lens.slice(1, 31).every((x) => x === 34), 'the drag that takes the camera');
  assert.ok(lens[50] > 34 && lens[50] < 45); assert.ok(lens.slice(51, 66).every((x) => x === lens[50]), 'the wheel in the middle of it');
  assert.ok(lens[66] - lens[65] < .05, 'gently again'); assert.equal(lens.at(-1), 45);
});
