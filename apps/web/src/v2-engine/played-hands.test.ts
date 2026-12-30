// #12041: whoever plays a thing whose entry says what each hand does and where has them there: at a neck and at strings, at strings from both sides, with sticks
// on bars, at the thing's own size; a creator's own instrument as well as the library's. The entries through the page's own bridge and takes, on the real rigs.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { sampleTake } from '../../../../mars/viewer/engine/take/replay.ts';
import type { Take } from '../../../../mars/viewer/engine/take/types.ts';
import { playedReady, type PlayedAt as Shown } from '../../../../mars/viewer/app/engine-view/activity-poses.ts';
import { CHARACTER_WIRE } from '../../../../mars/viewer/app/engine-view/character-wire.ts';
import { HumanViews, setHumanGround } from '../../../../mars/viewer/app/engine-view/humans.ts';
import { pianoNotes } from '../../../../mars/viewer/app/engine-view/piano-score.ts';
import { palm, type Arm } from '../../../../mars/viewer/app/engine-view/rig.ts';
import { V2Bridge, entityOf } from './bridge.ts';
import { skinOf, template } from './hand-reach-fixture.ts';
import { nodeRec } from './history-nodes.ts';
import { pointsIn, setKindEntries } from './kind-entries.ts';
import { nativeId } from './source/carry-fields.ts';
import type { NodeRec } from './source/source.ts';
import { contentKinds } from './step-stretch.ts';
import { handsAt, placesOf } from './played-at.ts';
import { TICK_US } from './takes.ts';
import { setKindFields } from './world-state.ts';

type Point = { role: string; at_mm: number[]; plays?: string };
/** What a creator makes: a harp one stands at, and bars struck with two sticks; its front to +z, where whoever plays it stands. */
const own = (points: Record<string, Point>) => ({ state: { music: { n: 28, type: 'enum', values: ['silent', 'calm'], default: 'silent' } }, links: { player: { n: 1, from: 'soul', most: 1 } }, points });
const HARP = own({ front: { role: 'stand', at_mm: [0, 0, 400] }, strings: { role: 'contact', at_mm: [0, 1150, 20], plays: 'pluck' } });
const BARS = own({ low: { role: 'contact', at_mm: [-220, 860, 0], plays: 'beat' }, high: { role: 'contact', at_mm: [220, 860, 0], plays: 'beat' } });
const { all, state } = contentKinds(), enc = (e: unknown) => new TextEncoder().encode(JSON.stringify(e));
setKindFields({ ...state, 'me:harp': { music: [28, 'enum', 'silent', ['silent', 'calm']] } } as never);
setKindEntries(new Map([...Object.entries(all).map(([kind, e]) => [kind, enc(e)] as const), ['me:harp', enc(HARP)] as const]));
await playedReady();

const Q = 2 ** 30, S = 1_000_000, T0 = 1_000_000_000_000, MUSIC = 28;
const id = (n: number) => [new Uint8Array(16), n], name = (n: number) => nativeId(id(n)), entity = entityOf(name(1));
const raw = (n: number, kind: string, parent: number | null, at: number[], rot = [Q, 0, 0, 0], music?: string) => new Map<number, unknown>([[1, id(n)], [2, kind], ...(parent === null ? [] : [[3, id(parent)]] as [number, unknown][]),
  [6, new Map<number, unknown>(music ? [[MUSIC, music]] : [])], [7, new Map<number, unknown>([[2, at], [3, rot]])], [8, new Map([[1, T0]])]]);

test("a creator's own harp: the page's take says where both hands go, at the harp's own size, and lets go of it after", () => {
  for (const size of [0.8, 1, 1.25]) {
    const bridge = new V2Bridge({ rulesVersion: 'test/1' }), give = (m: object) => bridge.receive(m as never), a = Math.PI / 4;
    const harp = (playing: boolean): NodeRec => ({ ...nodeRec(raw(2, 'me:harp@1', 0, [3 * S, 0, 2 * S], [Q, 0, 0, 0], playing ? 'calm' : 'silent')), scale: Math.round(size * S), ...(playing ? { links: [['me:player', name(1)]] } : {}) }) as NodeRec;
    const body = nodeRec(raw(1, 'souls:body@1', 0, [3 * S, 0, 2.4 * S], [Math.round(Math.cos(a) * Q), 0, Math.round(Math.sin(a) * Q), 0]));
    give({ t: 'snapshot', s: { nodes: [nodeRec(raw(0, 'souls:place@1', null, [0, 0, 0])), body, harp(false)], removed: [] } });
    for (let s = 0; s < 10; s += 0.5) give({ t: 'part', p: { number: s * 2, from: T0 + s * S, to: T0 + (s + 0.5) * S, nodes: s === 2 ? [harp(true)] : s === 6 ? [harp(false)] : [], removed: [], samples: [] } });
    const at = (s: number) => { const tick = (T0 + s * S) / TICK_US, c = [...bridge.view.takes.chunks as unknown as { take: unknown; fromTick: number; toTick: number }[]].reverse().find((x) => x.fromTick <= tick && tick < x.toTick)!;
      return Object.entries(sampleTake(c.take as Take, s + (T0 - c.fromTick * TICK_US) / S).entities).flatMap(([k, e]) => (k.startsWith(entity) ? [(e as { state: { playedAt?: Shown } }).state.playedAt] : []))[0]; };
    const shown = at(4)!, both = shown[5]!, want = [0.4 - 0.02 * size, 1.15 * size];
    assert.equal(shown[3], size);
    for (const [i, hand] of both.entries()) assert.ok(Math.abs(hand![0] - want[0]) < 0.002 && Math.abs(hand![1] - want[1]) < 0.002 && Math.abs(hand![2] - (i ? 0.09 : -0.09) * size) < 0.002 && hand![3] === 'pluck', `${size}: ${JSON.stringify(both)}`);
    assert.deepEqual([at(6.2), at(8.9) ?? null], [shown, null]);
  }
});

test('one hand at each of the two nearest places, the left one further left, or both at the only one; none where nobody gets', () => {
  const at = (ahead: number, up: number, right: number, plays?: string) => ({ at: [ahead * 1000, up * 1000, right * 1000] as const, size: 1, along: Math.PI / 2, plays }), hands = (...places: ReturnType<typeof at>[]) => handsAt(places, [0, 0, 0], 0)?.[5];
  const neck = [0.3, 1, -0.4, 'hold'] as const, strings = [0.2, 0.9, 0.1, 'pluck'] as const;
  assert.deepEqual([hands(at(...neck), at(...strings)), hands(at(...strings), at(...neck))], [[neck, strings], [neck, strings]]);
  assert.deepEqual(hands(at(0.3, 0.8, 0, 'pluck'), at(0.3, 1.2, 0.01, 'hold')), [[0.3, 1.2, 0.01, 'hold'], [0.3, 0.8, 0, 'pluck']], 'one above the other');
  assert.deepEqual(hands(at(0.9, 1, 0, 'strike'), at(0.4, 1, 0.2, 'strike'), at(0.4, 1, -0.2, 'strike'), at(0.4, 1, -1.5, 'strike')), [[0.4, 1, -0.2, 'strike'], [0.4, 1, 0.2, 'strike']]);
  assert.deepEqual(hands(at(0.4, 1, 0, 'pluck'), at(0.4, 1, -1.5, 'pluck')), [[0.4, 1, -0.09, 'pluck'], [0.4, 1, 0.09, 'pluck']]);
  assert.equal(handsAt([at(-1, 1, 0, 'pluck')], [0, 0, 0], 0), null);
  assert.equal(handsAt([at(0.4, 0.9, 0)], [0, 0, 0], 0)!.length, 5, 'where the entry says nothing: as it was');
});

/** Where who stands or sits at `from` (mm), facing `heading`, is shown to play a thing by its entry's `points`. */
const shownAt = (points: Record<string, Point>, size: number, from: number[], heading: number) => handsAt(placesOf({ p: [0, 0, 0], q: null }, (_, v) => v, size, pointsIn({ points }).values()), from, heading) as Shown;
type Seen = { arms: Arm[]; prop?: { kind: string; obj: THREE.Object3D } };
/** The page's picture of the player at `seconds`; `more`: what else its state says. */
function drawn(views: HumanViews, playedAt: Shown, seconds: number, seat?: number, more: object = {}): { root: THREE.Object3D; v: Seen; side: (left: boolean) => Arm } {
  views.setFrame([{ id: 'b.7', p: [0, 0, 0], yaw: 0, walk: 0, walkDist: 0, activity: 'play-music', instrument: 'piano', playedAt, baseActivity: seat ? 'sit' : 'idle', ...(seat ? { seatHeight: seat } : {}), ...more } as never], seconds); views.render(1);
  const root = views.bodyObject('b.7')!; root.updateMatrixWorld(true);
  const v = [...(views as unknown as { views: Map<string, Seen> }).views.values()][0];
  return { root, v, side: (left) => v.arms.find((a) => (a.side > 0) === left)! };
}
/** The world place of one of the hands' `[ahead, up, right]`, and how far from it the nearest of the hand's skin is, m. */
const place = (h: readonly unknown[]) => new THREE.Vector3(h[0] as number, h[1] as number, h[2] as number);
function off(root: THREE.Object3D, arm: Arm, to: THREE.Vector3): number {
  let least = Infinity; const p = new THREE.Vector3();
  for (const { mesh, points } of skinOf(root, arm)) for (const n of points) least = Math.min(least, mesh.getVertexPosition(n, p).applyMatrix4(mesh.matrixWorld).distanceTo(to));
  return least;
}

test('on every visitor the hands are at their places: the guitar on its stool, a harp, bars under two sticks', async (t) => {
  setHumanGround(() => 0);
  try {
    const guitar = (all as unknown as Record<string, { points: Record<string, Point>; slots: { seat: { at_mm: number[] } } }>)['eden:guitar_stool'], seat = guitar.slots.seat.at_mm[1] / 1000;
    for (const wire of Object.keys(CHARACTER_WIRE)) {
      const tpl = await template(wire), views = new HumanViews(); views.setTemplates([tpl]);
      try {
        await t.test(`${wire}: one hand at the guitar's neck, one at its strings, and the guitar between them`, () => {
          for (const seconds of [40, 40.3, 41.1]) {
            const at = shownAt(guitar.points, 1, [0, 0, 0], Math.PI / 2), { root, v, side } = drawn(views, at, seconds, seat, { instrument: 'guitar' }), [neck, strings] = at[5]!.map((h) => place(h!));
            assert.deepEqual(at[5]!.map((h) => h![3]), ['hold', 'pluck']);
            assert.ok(off(root, side(true), neck) < 0.03 && off(root, side(false), strings) < 0.05, `${off(root, side(true), neck)} m from the neck, ${off(root, side(false), strings)} m from the strings`);
            assert.ok(palm(side(true), new THREE.Vector3()).distanceTo(palm(side(false), new THREE.Vector3())) > 0.38, 'the hands are apart');
            // the drawn guitar's neck runs through the left hand's place
            assert.equal(v.prop?.kind, 'guitar'); const here = neck.clone().applyMatrix4(v.prop!.obj.matrixWorld.clone().invert());
            assert.ok(Math.abs(here.z) < 0.03 && Math.abs(here.x) < 0.08 && here.y > 0.3 && here.y < 0.67, `on the neck: ${here.toArray()}`);
          }
        });
        await t.test(`${wire}: a harp's strings, a hand on either side`, () => {
          for (const size of [0.8, 1, 1.25]) for (const seconds of [40, 40.3, 41.1]) {
            const at = shownAt(HARP.points, size, [0, 0, 400], -Math.PI / 2), { root, side } = drawn(views, at, seconds);
            at[5]!.forEach((h, i) => { const d = off(root, side(!i), place(h!)); assert.ok(d < 0.05, `${size}, ${i ? 'right' : 'left'}: ${d} m`); });
          }
        });
        await t.test(`${wire}: each stick is on its bar as its note is heard, and over it between`, () => {
          let struck = 0;
          for (let i = 0; i < 80; i++) {
            const seconds = 40 + i / 20, at = shownAt(BARS.points, 1, [0, 0, 500], -Math.PI / 2), { root, v } = drawn(views, at, seconds);
            v.prop!.obj.updateMatrixWorld(true); assert.equal(v.prop!.kind, 'drumsticks');
            at[5]!.forEach((h, hand) => {
              const stick = v.prop!.obj.children[hand] as THREE.Mesh, box = new THREE.Box3().setFromObject(stick), tip = stick.localToWorld(new THREE.Vector3(0, (stick.geometry.boundingBox ?? (stick.geometry.computeBoundingBox(), stick.geometry.boundingBox!)).max.y, 0));
              const over = box.min.y - h![1], sounds = pianoNotes(root.name, seconds - 1e-3, seconds + 1e-3).some((n) => n.hand === hand);
              assert.ok(over > -0.012 && over < 0.13, `${over} m over the bar`); assert.ok(Math.abs(tip.x - h![0]) < 0.03 && Math.abs(tip.z - h![2]) < 0.07, 'over its own bar');
              if (sounds) { struck++; assert.ok(over < 0.02, `struck at ${over} m`); }
            });
          }
          assert.ok(struck > 3, `${struck} strikes seen`);
        });
      } finally { views.clear(); }
    }
  } finally { setHumanGround(null); }
});

test('the arms come to the thing and leave it without a jump', async () => {
  setHumanGround(() => 0);
  const tpl = await template(Object.keys(CHARACTER_WIRE)[0]);
  try {
    for (const [points, from, seat] of [[HARP.points, [0, 0, 400], 0], [BARS.points, [0, 0, 500], 0]] as const) {
      const views = new HumanViews(); views.setTemplates([tpl]);
      const at = shownAt(points, 1, from as unknown as number[], -Math.PI / 2); let last: THREE.Vector3[] | undefined, most = 0;
      for (let i = 0; i < 180; i++) {
        const s = i / 60, plays = s >= 0.5 && s < 2, gone = s >= 2;
        const { v } = drawn(views, at, 40 + s, seat, plays ? { activityAge: s - 0.5, prevActivity: 'idle' } : { activity: 'idle', instrument: undefined, ...(gone ? { activityAge: s - 2, prevActivity: 'play-music', prevActivityDuration: 1.5 } : { activityAge: 9, playedAt: undefined }) });
        const now = v.arms.map((a) => palm(a, new THREE.Vector3())); if (last) most = Math.max(most, ...now.map((p, k) => p.distanceTo(last![k]))); last = now;
      }
      views.clear(); assert.ok(most < 0.05, `${most} m in one picture`);
    }
  } finally { setHumanGround(null); }
});
