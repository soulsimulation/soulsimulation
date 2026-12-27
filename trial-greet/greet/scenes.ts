import { V2Bridge } from '../../apps/web/src/v2-engine/bridge.ts'; import { RecordedGaitContinuity } from '../../mars/viewer/app/engine-view/recorded-gait-continuity.ts';
import { appearanceFromSeed } from '../../apps/web/src/humanoid/look-seeded.ts';
const Q = 2 ** 30; export const T0 = 1_000_000_000_000, PART = 600_000, AT = T0 + 2_900_000;
const BODY = 'souls:humanoid@1', SEAT = 'fixture:seat@1', enc = (v: unknown) => new TextEncoder().encode(JSON.stringify(v));
const family = { kind: BODY, resources: [{ name: 'souls:hand-left', class: 2, slot: 1 }, { name: 'souls:hand-right', class: 2, slot: 2 }] };
const facing = (deg: number) => { const a = deg * Math.PI / 180; return [Math.round(Math.cos(a / 2) * Q), 0, Math.round(-Math.sin(a / 2) * Q), 0]; };
/** [move, begins s, ends of its phases s from its begin, aimed at the other, limb 1 left 2 right] */
type Move = [string, number, number[], boolean?, (1 | 2)?];
export type Scene = { say: string; bodies: { x: number; z: number; to: number; look?: number; seated?: boolean; moves: Move[] }[]; camera: number[][]; from: number; until: number; at?: number[]; greet?: object };
const HS = [.6, 1.8, 2.3], HF = [.4, .8], HUG = [.7, 2.2, 2.8], WAVE = [.3, 1.2], HOLD = [.6, 1e3];
const TALL = 18, SMALL = 14, A = 1, B = 7;
/** two at the places the library's kinds give them: .55 m apart, facing each other along z */
const two = (say: string, moves: Move[], until: number, at: number[], looks = [A, B], gap = .275): Scene => ({ say, bodies: [{ x: 0, z: -gap, to: 90, look: looks[0], moves }, { x: 0, z: gap, to: -90, look: looks[1], moves }],
  camera: [[2.3, 1.45, .0, 0, 1.12, 0, 40], [1.35, 1.75, 1.35, 0, 1.15, 0, 40]], from: -.4, until, at });
const CLOSE = (y: number) => [[1, y + .2, .15, 0, y, 0, 26], [-.35, y + .75, .3, 0, y, 0, 32]];
export const SCENES: Record<string, Scene> = {
  handshake: two('a handshake', [['handshake', 0, HS, true, 2]], 3.4, [.3, .6, 1, 1.4, 1.8, 2.1, 2.29, 2.32, 2.5]),
  high_five: two('a high five', [['high_five', 0, HF, true, 2]], 1.8, [.2, .4, .6, .79, .82, 1]),
  fist_bump: two('a fist bump', [['fist_bump', 0, HF, true, 2]], 1.8, [.2, .4, .6, .79, .82, 1]),
  hug: two('a hug', [['hug', 0, HUG, true]], 3.9, [.35, .7, 1.4, 2.2, 2.5, 2.79, 2.82, 3.1]),
  wave_handshake: two('a wave, then a handshake', [['wave', 0, WAVE, true, 2], ['handshake', 1.2, HS, true, 2]], 4.6, [1.1, 1.19, 1.22, 1.5, 1.8, 3]),
  wave_hug: two('a wave, then a hug', [['wave', 0, WAVE, true, 2], ['hug', 1.2, HUG, true]], 5, [1.1, 1.19, 1.22, 1.5, 1.9, 3]),
  handshake_sizes: two('a handshake, the tallest and the smallest', [['handshake', 0, HS, true, 2]], 3.4, [.6, 1, 1.8], [TALL, SMALL]),
  high_five_sizes: two('a high five, the tallest and the smallest', [['high_five', 0, HF, true, 2]], 1.8, [.4, .6, .79], [TALL, SMALL]),
  hug_sizes: two('a hug, the tallest and the smallest', [['hug', 0, HUG, true]], 3.9, [.7, 1.4, 2.2], [TALL, SMALL]),
  hold_hands: { ...two('they hold hands', [['hold_hand', 0, HOLD, true]], 2.6, [.3, .6, 1, 2]), bodies: [{ x: 0, z: -.29, to: 0, look: A, moves: [['hold_hand', 0, HOLD, true]] }, { x: 0, z: .29, to: 0, look: B, moves: [['hold_hand', 0, HOLD, true]] }] },
  hold_hands_sizes: { ...two('they hold hands, the tallest and the smallest', [['hold_hand', 0, HOLD, true]], 2.6, [1, 2]), bodies: [{ x: 0, z: -.29, to: 0, look: TALL, moves: [['hold_hand', 0, HOLD, true]] }, { x: 0, z: .29, to: 0, look: SMALL, moves: [['hold_hand', 0, HOLD, true]] }] },
  high_five_seated: { ...two('a high five, one standing, one seated', [['high_five', 0, HF, true, 2]], 1.8, [.2, .4, .6, .82]), bodies: [{ x: 0, z: -.3, to: 90, look: A, moves: [['high_five', 0, HF, true, 2]] }, { x: 0, z: .3, to: -90, look: B, seated: true, moves: [['high_five', 0, HF, true, 2]] }] },
  bow: two('they bow to each other', [['bow', 0, [.5, 1.1], true]], 2.2, [.5, 1], [A, B], .6),
  seated: { ...two('seated side by side, at rest', [], 1.6, [1]), bodies: [{ x: 0, z: -.4, to: 0, look: A, seated: true, moves: [] }, { x: 0, z: .4, to: 0, look: B, seated: true, moves: [] }], camera: [[1.9, 1.2, 0, 0, .75, 0, 40], [1.3, 1.4, 1.1, 0, .75, 0, 40]] },
  try_h0: { ...two('h0 {}', [['handshake', 0, HS, true, 2]], 1.0, []), camera: CLOSE(1), greet: {} },
  try_h1: { ...two('h1 { curl: .55 }', [['handshake', 0, HS, true, 2]], 1.0, []), camera: CLOSE(1), greet: { curl: .55 } },
  try_h2: { ...two('h2 { curl: .6, fingers: [1, 0, .35] }', [['handshake', 0, HS, true, 2]], 1.0, []), camera: CLOSE(1), greet: { curl: .6, fingers: [1, 0, .35] } },
  try_h3: { ...two('h3 { curl: .6, fingers: [1, 0, -.3] }', [['handshake', 0, HS, true, 2]], 1.0, []), camera: CLOSE(1), greet: { curl: .6, fingers: [1, 0, -.3] } },
  try_h4: { ...two('h4 { curl: .65, fingers: [1, -.3, .15] }', [['handshake', 0, HS, true, 2]], 1.0, []), camera: CLOSE(1), greet: { curl: .65, fingers: [1, -.3, .15] } },
  try_h5: { ...two('h5 { curl: .65, off: [.02, .02], fingers: [1, -.2, .3] }', [['handshake', 0, HS, true, 2]], 1.0, []), camera: CLOSE(1), greet: { curl: .65, off: [.02, .02], fingers: [1, -.2, .3] } },
  try_h6: { ...two('h6 { curl: .5, off: [.03, .02], fingers: [1, -.25, .1] }', [['handshake', 0, HS, true, 2]], 1.0, []), camera: CLOSE(1), greet: { curl: .5, off: [.03, .02], fingers: [1, -.25, .1] } },
  try_f0: { ...two('f0 {}', [['fist_bump', 0, HF, true, 2]], .42, []), camera: CLOSE(1.15), greet: {} },
  try_f1: { ...two('f1 { off: [-.085, 0] }', [['fist_bump', 0, HF, true, 2]], .42, []), camera: CLOSE(1.15), greet: { off: [-.085, 0] } },
  try_f2: { ...two('f2 { off: [-.085, 0], faces: [0, -1, 0] }', [['fist_bump', 0, HF, true, 2]], .42, []), camera: CLOSE(1.15), greet: { off: [-.085, 0], faces: [0, -1, 0] } },
  try_f3: { ...two('f3 { off: [-.095, 0], fingers: [1, 0, -.12] }', [['fist_bump', 0, HF, true, 2]], .42, []), camera: CLOSE(1.15), greet: { off: [-.095, 0], fingers: [1, 0, -.12] } },
};
export function takesOf(s: Scene) {
  const b = new V2Bridge({ rulesVersion: 'greet/1' }), node = (id: string, parent: string | null, kind: string, pos: number[], extra = {}) => ({ id, parent, kind, pos, slot: null, rot: [Q, 0, 0, 0], at: null, ...extra });
  const ids = s.bodies.map((_, i) => `b.${i + 7}`), hash = (i: number) => ((i + 1).toString(16).padStart(2, '0')).repeat(32), mm = (n: number) => Math.round(n * 1e6);
  b.looks(s.bodies.map((x, i) => ({ hash: hash(i), size: 'standard', legacy: [{ family: 'humanoid', params: { height: (appearanceFromSeed((x.look ?? 0) * 7919 + 3) as any).height } }], resources: [['souls:hand-left', 2, 1], ['souls:hand-right', 2, 2]] })) as never);
  b.receive({ t: 'snapshot', s: { removed: [], nodes: [node('w.0', null, 'souls:place@1', [0, 0, 0], { family }), node('k.2', null, 'souls:kind@1', [0, 0, 0], { defines: SEAT, entry: enc({ owner: 'thing', slots: { seat: { admits: 'body', posture: 'sit', at_mm: [0, 460, 0], yaw_mdeg: 0 } } }) }),
    ...s.bodies.flatMap((x, i) => [...(x.seated ? [node(`t.${i + 1}`, 'w.0', SEAT, [mm(x.x), 0, mm(x.z)], { rot: facing(x.to - 90) })] : []), node(ids[i], x.seated ? `t.${i + 1}` : 'w.0', BODY, x.seated ? [0, 0, 0] : [mm(x.x), 0, mm(x.z)], { body: hash(i), soul: `greet-${i}`, ...(x.seated ? { slot: 1, at: T0 } : { rot: facing(x.to) }) })])] } } as never);
  const moves = s.bodies.flatMap((x, i) => x.moves.map(([name, at, ends, aimed, limb], k) => ({ body: ids[i], name: `souls:${name}`, start: AT + at * 1e6, ends: ends.map((e) => AT + (at + e) * 1e6), target: aimed ? ids[1 - i] : null, run: `m${i}-${k}`, ...(limb ? { limbs: [limb === 1 ? 'souls:hand-left' : 'souls:hand-right'] } : {}) })));
  for (let n = 0; n < 24; n++) { const from = T0 + n * PART; b.receive({ t: 'part', p: { number: n, from, to: from + PART, removed: [], samples: [], moves: moves.filter((m) => m.start >= from && m.start < from + PART), runEnds: [], nodes: [], carryChanges: [] } } as never); }
  const chunks = (b as any).view.takes.chunks.slice().sort((x: any, y: any) => x.take.startTick - y.take.startTick), gait = new RecordedGaitContinuity();
  return chunks.map((c: any) => ({ take: c.take, walked: gait.offsets(chunks as never, c as never) }));
}
/** A look for a sample, in the poses it comes from too. */
export const wear = (p: any, look: string): any => { const o = { ...p, bodyModel: look };
  for (const k of ['seatOrigin', 'clipOrigin', 'heldArmOrigin']) if (o[k]) o[k] = { ...o[k], ...(o[k].sample ? { sample: wear(o[k].sample, look) } : {}), ...(o[k].history ? { history: o[k].history.map((h: any) => ({ ...h, sample: wear(h.sample, look) })) } : {}) };
  if (o.seatGlide?.startSample) o.seatGlide = { ...o.seatGlide, startSample: wear(o.seatGlide.startSample, look) }; return o; };
