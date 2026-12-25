// #10535: a link that names the camera's place opened with the angle of view of Broadcast's last shot (a riding Soul's,
// 34 degrees instead of 45). Here the page's own frameEntityWorld is run, taken from the source, with a page around it that
// Broadcast has just filmed.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { linkPlace, pointPose } from './place-link.ts';
import { soulFromFragment } from './soul-link.ts';

const source = readFileSync(new URL('./LiveWorld.tsx', import.meta.url), 'utf8');
const start = source.indexOf('const frameEntityWorld=()=>'), lineEnd = source.indexOf('\n', source.indexOf("context.current.setCameraMode('manual');};", start));
const code = stripTypeScriptTypes(source.slice(start, lineEnd));

type Kept = { eye: number[]; target: number[]; pending: boolean; broadcast: boolean } | null;
const point = () => { const v = { p: [0, 0, 0], set(...p: number[]) { v.p = p; }, fromArray(p: readonly number[]) { v.p = [...p]; }, toArray: () => v.p }; return v; };
/** What the page has once its world is framed: the angle, the camera mode and the eye. Broadcast filmed with `filmed` degrees. */
function framed(search: string, { filmed = 34.3, kept = null as Kept, pin = null as { eye: number[]; at: number[] } | null, opening = () => ({ target: [0, 0, 0], eye: [9, 9, 9], opening: null }) as object } = {}) {
  const position = point(), target = point(), current = { cameraMode: 'broadcast', setCameraMode() {} };
  const run = new Function('linkPlace', 'pointPose', 'location', 'entityLayer', 'entityView', 'shotMode', 'shotPin', 'camera', 'controls', 'context', 'adopted', 'worldArrivalPose', 'broadcast', 'sayLinkNote', 'LINK_NOTES', 'logicalFov',
    `let entityWorldFramed=false,arrivalPending=null;${code}\nframeEntityWorld();return logicalFov;`);
  const angle = run(linkPlace, pointPose, { search }, { active: true, groundAt: () => 0, worldExtent: () => 1000 }, { current: kept }, !!pin, () => pin,
    { position, aspect: 16 / 9, lookAt() {} }, { target }, { current }, null, opening, {}, () => {}, {}, filmed) as number;
  return { angle, mode: current.cameraMode, eye: position.p };
}

test('an address that names its camera opens at 45 degrees, whatever Broadcast filmed before', () => {
  assert.deepEqual(framed('?eye=1,2,3&at=4,5,6'), { angle: 45, mode: 'manual', eye: [1, 2, 3] });
  assert.deepEqual(framed('?at=10,20'), { angle: 45, mode: 'manual', eye: [10, 12, 42] });
  assert.deepEqual(framed('', { pin: { eye: [7, 8, 9], at: [0, 0, 0] } }), { angle: 45, mode: 'manual', eye: [7, 8, 9] });
});

test('every other opening keeps the angle it had, to the last digit', () => {
  const filmed = 34.29999999999999, eye = [1, 1, 1], target = [0, 0, 0];
  assert.equal(framed('', { filmed }).angle, filmed, 'the world opens as usual');
  assert.equal(framed('?at=9000,0', { filmed }).angle, filmed, 'a point off the map');
  assert.deepEqual(framed('', { filmed, kept: { eye, target, pending: false, broadcast: true } }), { angle: filmed, mode: 'broadcast', eye }, 'Broadcast goes on');
  assert.deepEqual(framed('', { filmed, kept: { eye, target, pending: false, broadcast: false } }), { angle: filmed, mode: 'manual', eye }, "a person's own camera");
});

// #10604: the world's own opening moved to its busiest spot. A link that names a place never asks for that opening.
test('a link with a place in it opens on that place and never asks where the world would open', () => {
  let asked = 0; const opening = () => { asked++; return { target: [0, 0, 0], eye: [9, 9, 9], opening: null }; };
  for (const search of ['?eye=1,2,3&at=4,5,6', '?at=10,20', '?at=10,0,20']) framed(search, { opening });
  assert.equal(asked, 0); assert.deepEqual(framed('?at=10,0,20').eye, [10, 12, 42]);
  framed('', { opening }); framed('?at=9000,0', { opening }); assert.equal(asked, 2, 'only a plain address, or a point off the map, does');
  assert.equal(soulFromFragment('#soul/s_abc'), 's_abc', "a link with a Soul names the Soul, not a place: the camera's flight to it is untouched");
});
