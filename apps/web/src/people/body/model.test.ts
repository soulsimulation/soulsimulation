// The one body model (people/body/model.ts) is the measured rig (OWNER_DECISIONS 2026-09-28 "Body model =
// the measured rig", people.md "The body") and internally consistent: the stated reach numbers and the
// posture bands agree, the bands follow from the rig's proportions, and the hands are within an arm of the shoulders.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { dcos, dsin } from '../../../../../packages/protocol/src/math.ts';
import { BODY_MODEL as M, restHand, carryHand, type BodyFrame } from './model.ts';
import type { Vec3 } from '../../../../../packages/protocol/src/math.ts';

const DEG = Math.PI / 180;
const d3 = (a: Vec3, b: Vec3) => Math.sqrt((a[0] - b[0]) ** 2 + (a[1] - b[1]) ** 2 + (a[2] - b[2]) ** 2);

test('body model = the measured rig (W9, poses.spec.ts "body model", within 2 cm)', () => {
  assert.equal(M.shoulderHeight, 1.34);
  assert.equal(M.shoulderHalf, 0.15);
  assert.equal(M.armLength, 0.62);
  assert.equal(M.overheadReach, 2.0);
  assert.ok(Math.abs(M.overheadMax - 2.06) < 1e-9);
  assert.equal(M.reachDownBelowFeet, 0.5);
  assert.equal(M.maxHorizontalFromFeet, 0.8);
  // measured: shoulders 1.340, half-width 0.116–0.146, arm 0.620, overhead 1.997 / 2.057, reach-down 0.35–0.54 at 0.45 m out, out 0.78–0.96
  assert.ok(Math.abs(M.overheadReach - 1.997) <= 0.02 && Math.abs(M.overheadMax - 2.057) <= 0.02);
  assert.ok(M.shoulderHalf >= 0.116 - 0.02 && M.shoulderHalf <= 0.146 + 0.02);
  assert.ok(M.reachDownBelowFeet >= 0.35 && M.reachDownBelowFeet <= 0.54, 'reach-down within the measured range');
  assert.ok(M.maxHorizontalFromFeet >= 0.78 - 0.02 && M.maxHorizontalFromFeet <= 0.96, 'kneel reach-out within the measured range');
  assert.equal(M.mouthHeight, 1.58, "the renderer's measured mouth point (humans.ts)");
});

test('body model is internally consistent: overhead, caps vs envelopes, bands from the rig, landmarks', () => {
  // overhead ≈ shoulders + arm + shrug (the elbow never locks: a little under)
  assert.ok(Math.abs(M.overheadReach - (M.shoulderHeight + M.armLength + M.shrug)) <= 0.05);
  assert.ok(M.overheadReach <= M.shoulderHeight + M.armLength + M.shrug + 1e-9);
  assert.equal(M.overheadMax, M.overheadReach + M.heelRaise);
  // every posture tops out at shoulders + shrug + heels, so an arm straight up reaches overheadMax (the stated cap binds)
  const top = M.shoulderHeight + M.shrug + M.heelRaise;
  for (const [name, pz] of Object.entries(M.posture)) {
    assert.ok(Math.abs(pz.hi - top) < 1e-9, `${name}.hi = shoulders + shrug + heels`);
    assert.ok(pz.lo < pz.hi && pz.lean >= 0 && pz.lean < M.armLength, name);
  }
  const up = M.posture.upright;
  assert.ok(M.reachDownBelowFeet <= M.armLength);
  const bent = M.posture.bentOver;
  // a kneeling body's shoulders stay above the deck (people.md "The body": no shoulders below the feet)
  assert.ok(bent.lo >= 0);
  // bands from the rig: torso = shoulders − hips; squat and kneel shoulder heights = hips + torso × cos(bend)
  const R = M.rig;
  assert.ok(Math.abs(R.torso - (M.shoulderHeight - R.hip)) < 1e-9);
  assert.ok(Math.abs(M.posture.crouch.lo - (R.squatHip + R.torso * dcos(R.squatBend * DEG))) <= 0.01);
  assert.ok(Math.abs(bent.lo - (R.kneelHip + R.torso * dcos(R.kneelBend * DEG))) <= 0.01);
  assert.ok(up.lo < M.shoulderHeight && up.lo > R.hip, 'upright: knees soft, shoulders above the hips');
  // landmarks: hands within an arm of their shoulder
  const b: BodyFrame = { o: [0, 0, 0], f: [1, 0], r: [0, 1], drop: 0 };
  for (const [h, side] of [['left', -1], ['right', 1]] as const) {
    const shoulder: Vec3 = [0, M.shoulderHeight, side * M.shoulderHalf];
    assert.ok(d3(restHand(b, h), shoulder) <= M.armLength + 0.005, `${h} rest hand within an arm (${d3(restHand(b, h), shoulder).toFixed(4)})`);
    assert.ok(d3(carryHand(b, h), shoulder) <= M.armLength, `${h} carry hand within an arm`);
  }
  assert.ok(Math.abs(M.restHand.up - (M.shoulderHeight - M.armLength)) < 1e-9, 'rest hand = shoulders − arm');
});

test('prone receiver + rise (owner feedback §13; W32): the model is the measured rig lying at the edge (woman template), bands derived from it and consistent through the rise', () => {
  const P = M.prone, R = M.rig, pz = P.posture;
  // measured (W29, e2e/prone.spec.ts, people.md "The body"): chest 0.097 (punk) – 0.102 (woman); Torso joint →
  // shoulders 0.27 / 0.19; tip joint 0.08 past the lip; lying hips 0.15; tipped 60° the shoulders −0.10 / −0.03 and the
  // reach straight down 0.80 / 0.73 m. The model is the woman (the smaller): every template reaches what it allows.
  assert.ok(P.chest >= 0.097 - 0.005 && P.chest <= 0.102 + 0.005, `chest ${P.chest}`);
  assert.equal(P.overEdge, 0.19, 'tip joint → shoulders: the woman template');
  assert.equal(P.tipPast, 0.08);
  assert.equal(P.tipUp, 0.15);
  assert.equal(P.girdle, 2 * M.shrug, 'the girdle reaches 2 × shrug (renderer GIRDLE 0.1)');
  // the construction reproduces the measured tipped shoulders for both templates (within 1 cm)
  const shoulderAtTip = (over: number, chest: number) => {
    const dz = chest - P.tipUp, d = Math.sqrt(over * over - dz * dz);
    return P.tipUp + dz * dcos(P.tipMax * DEG) - d * dsin(P.tipMax * DEG);
  };
  const woman = shoulderAtTip(0.19, 0.102), punk = shoulderAtTip(0.27, 0.097);
  assert.ok(Math.abs(woman - -0.03) <= 0.01 && Math.abs(punk - -0.1) <= 0.01, `tipped shoulders woman ${woman.toFixed(3)} punk ${punk.toFixed(3)}`);
  // reach straight down = shoulders + girdle + 0.97 × arm (the elbow never locks, as overhead): woman 0.73 = the cap
  const reach = (sh: number) => -sh + P.girdle + 0.97 * M.armLength;
  assert.equal(P.reachDown, Math.floor(reach(shoulderAtTip(P.overEdge, P.chest)) * 100) / 100);
  assert.equal(P.reachDown, 0.73);
  assert.ok(Math.abs(reach(woman) - 0.73) <= 0.02 && Math.abs(reach(punk) - 0.8) <= 0.02, `rig reach woman ${reach(woman).toFixed(3)} punk ${reach(punk).toFixed(3)}`);
  assert.ok(reach(punk) - P.reachDown >= 0.06, 'punk / casual reach ≥ 6 cm more (slack)');
  assert.ok(P.reachDown > M.reachDownBelowFeet + 0.2, 'prone reaches well below the kneel rule');
  // the band: lo = tipped shoulders − girdle (rounded), hi = lying flat; the cylinder reaches past the cap straight down
  assert.ok(Math.abs(pz.prone.lo - (shoulderAtTip(P.overEdge, P.chest) - P.girdle)) <= 0.005, `prone band bottom ${pz.prone.lo}`);
  assert.ok(Math.abs(pz.prone.hi - (P.chest + P.girdle)) < 1e-9, 'lying flat + girdle');
  assert.ok(M.armLength - pz.prone.lo >= P.reachDown, 'the cap binds before the envelope (as overheadMax)');
  assert.ok(P.back >= 0.28, 'S is standable: ≥ the spatial body radius (0.28 m) from the lip');
  assert.equal(P.edgeReach, M.reachDownOut);
  // the rise: push-up (one straight arm on the deck) → kneel-up (knees, torso rising) → stand (bentOver)
  assert.deepEqual([pz.pushUp.lo, pz.pushUp.lean], [pz.prone.lo, pz.prone.lean], 'push-up starts from prone');
  assert.equal(pz.pushUp.hi, M.armLength, 'push-up tops out an arm above the deck');
  assert.equal(pz.kneelUp.lo, M.posture.bentOver.lo, 'kneel-up: kneeling bent over the edge …');
  assert.ok(Math.abs(pz.kneelUp.hi - (R.kneelHip + R.torso)) < 1e-9, '… to kneeling upright');
  assert.equal(pz.kneelUp.lean, M.posture.bentOver.lean);
  assert.ok(pz.pushUp.hi >= pz.kneelUp.lo && pz.kneelUp.hi <= M.posture.bentOver.hi && pz.prone.hi <= pz.pushUp.hi, 'the shoulder bands overlap phase to phase');
  const H = P.hip;
  assert.ok(H.prone < H.pushUp && H.pushUp <= H.kneelUp && H.kneelUp < H.stand, 'hips rise monotonically');
  assert.deepEqual([H.pushUp, H.kneelUp, H.stand], [R.kneelHip, R.kneelHip, R.hip]);
  // the body lying at the edge: toes → lip, tip joint, torso and head fit a 1.75 m person
  assert.ok(Math.abs(P.bodyBack - (R.hip + 0.06 - (P.back - R.torso / 3))) < 1e-9);
  assert.ok(P.bodyBack + P.back + P.tipPast + P.overEdge + P.head.on + P.head.r <= M.height, 'lying body length ≤ height');
});
