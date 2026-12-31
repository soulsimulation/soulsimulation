// #12026: whoever plays a thing by hand has its hands where the thing's entry names the place, at the thing's own size, sitting or
// standing: the world's records through the page's own bridge and takes, and the hands of the real rigs on the keys.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import * as THREE from 'three';
import { sampleTake } from '../../../../mars/viewer/engine/take/replay.ts';
import type { Take } from '../../../../mars/viewer/engine/take/types.ts';
import { CHARACTER_WIRE } from '../../../../mars/viewer/app/engine-view/character-wire.ts';
import { HumanViews, keysReady, setHumanGround } from '../../../../mars/viewer/app/engine-view/humans.ts';
import { pianoHands } from '../../../../mars/viewer/app/engine-view/piano-score.ts';
import type { Arm } from '../../../../mars/viewer/app/engine-view/rig.ts';
import { V2Bridge, entityOf } from './bridge.ts';
import { skinOf, template } from './hand-reach-fixture.ts';
import { nodeRec } from './history-nodes.ts';
import { setKindEntries } from './kind-entries.ts';
import { nativeId } from './source/carry-fields.ts';
import type { NodeRec } from './source/source.ts';
import { contentKinds } from './step-stretch.ts';
import { handsAt } from './played-at.ts';
import { TICK_US } from './takes.ts';
import { setKindFields } from './world-state.ts';

const { all, state } = contentKinds();
setKindFields(state as never);
setKindEntries(new Map(Object.entries(all).map(([kind, e]) => [kind, new TextEncoder().encode(JSON.stringify(e))])));
await keysReady();
const Q = 2 ** 30, S = 1_000_000, T0 = 1_000_000_000_000, MUSIC = 28;
const id = (n: number) => [new Uint8Array(16), n], name = (n: number) => nativeId(id(n)), PLACE = 0, BODY = 1, THING = 2, entity = entityOf(name(BODY));
/** Turned about the upright by `deg`: 90 faces along +z. */
const turned = (deg: number) => { const a = deg * Math.PI / 360; return [Math.round(Math.cos(a) * Q), 0, Math.round(-Math.sin(a) * Q), 0]; };
const raw = (n: number, kind: string, parent: number | null, at: number[], rot = [Q, 0, 0, 0], music?: string) => new Map<number, unknown>([[1, id(n)], [2, kind], ...(parent === null ? [] : [[3, id(parent)]] as [number, unknown][]),
  [6, new Map<number, unknown>(music ? [[MUSIC, music]] : [])], [7, new Map<number, unknown>([[2, at], [3, rot]])], [8, new Map([[1, T0]])]]);

/** Where the page has the hands of who stands `out` m before a thing of `kind`, `size` times its kind's, and plays it; in the two pieces of the take after it stopped; and long after. */
function playedAt(kind: string, size: number, out: number, askew = 0): unknown[] {
  const bridge = new V2Bridge({ rulesVersion: 'test/1' }), give = (m: object) => bridge.receive(m as never);
  const thing = (playing: boolean): NodeRec => ({ ...nodeRec(raw(THING, kind, PLACE, [3 * S, 0, 2 * S], [Q, 0, 0, 0], playing ? 'calm' : 'silent')), scale: Math.round(size * S), ...(playing ? { links: [['eden:player', name(BODY)]] } : {}) }) as NodeRec;
  const body = nodeRec(raw(BODY, 'souls:body@1', PLACE, [3 * S, 0, (2 + out) * S], turned(-90 + askew)));
  give({ t: 'snapshot', s: { nodes: [nodeRec(raw(PLACE, 'souls:place@1', null, [0, 0, 0])), body, thing(false)], removed: [] } });
  for (let s = 0; s < 10; s += 0.5) give({ t: 'part', p: { number: s * 2, from: T0 + s * S, to: T0 + (s + 0.5) * S, nodes: s === 2 ? [thing(true)] : s === 6 ? [thing(false)] : [], removed: [], samples: [] } });
  const at = (s: number) => { const tick = (T0 + s * S) / TICK_US, c = [...bridge.view.takes.chunks as unknown as { take: unknown; fromTick: number; toTick: number }[]].reverse().find((x) => x.fromTick <= tick && tick < x.toTick)!;
    return Object.entries(sampleTake(c.take as Take, s + (T0 - c.fromTick * TICK_US) / S).entities).flatMap(([k, e]) => (k.startsWith(entity) ? [(e as { state: { playedAt?: unknown } }).state.playedAt] : []))[0]; };
  return [at(4), at(6.2), at(6.7), at(8.9)];
}

test('where the hands go is the place the thing names for it, at its own size, from where the body is', () => {
  for (const size of [0.8, 1, 1.25]) for (const askew of [0, 20, -20]) {
    const [plays, goes, gone, after] = playedAt('eden:keyboard_stand@1', size, 0.45, askew), want = [0.45 - 0.06 * size, 0.858 * size, 0, size, -askew * Math.PI / 180];
    assert.ok(Array.isArray(plays) && want.every((x, i) => Math.abs((plays as number[])[i] - x) < 0.002), `${size}: ${JSON.stringify(plays)}, not ${JSON.stringify(want)}`);
    assert.deepEqual([goes, gone], [plays, plays], 'the hands come away from the same place');
    assert.equal(after ?? null, null, 'and none long after');
  }
  assert.equal(playedAt('eden:drum_kit@1', 1, 0.45)[0] ?? null, null, 'a thing that names no such place');
});

test('of several places the nearest before the body, and none behind it or out of reach', () => {
  const at = (x: number, y: number, z: number, size = 1, along = Math.PI / 2) => ({ at: [x, y, z] as const, size, along });
  assert.deepEqual(handsAt([at(900, 800, 0), at(500, 900, 100, 2)], [0, 0, 0], 0), [0.5, 0.9, 0.1, 2, 0]);
  assert.deepEqual(handsAt([at(0, 800, 500, 1, 0)], [0, 0, 100], Math.PI / 2), [0.4, 0.8, 0, 1, 0]);
  assert.deepEqual(handsAt([at(500, 800, 0, 1, 0)], [0, 0, 0], 0), [0.5, 0.8, 0, 1, 0], 'at its short side: as it faces');
  assert.equal(handsAt([at(-300, 800, 0), at(2000, 800, 0), at(300, 800, 1000)], [0, 0, 0], 0), null);
});

test('the hands strike the keys at every size, sitting and standing, and lie over them between the notes', async (t) => {
  setHumanGround(() => 0);
  const most: Record<string, number[]> = {};
  try {
    for (const wire of Object.keys(CHARACTER_WIRE)) {
      const tpl = await template(wire);
      // where the keys are from the body: a keyboard one stands at, a piano one sits at (its bench and its keys at its own size), a side of its bench
      const plays = [0.8, 1, 1.25].flatMap((k) => [[`standing, ${k}`, k, [0.45 - 0.06 * k, 0.858 * k, 0, k, 0]], [`standing askew, ${k}`, k, [0.45 - 0.06 * k, 0.858 * k, 0, k, 0.35]], [`standing askew the other way, ${k}`, k, [0.45 - 0.06 * k, 0.858 * k, 0, k, -0.35]], [`sitting, ${k}`, k, [0.55 * k, 0.78 * k, 0, k, 0], 0.475 * k], [`on a side of the bench, ${k}`, k, [0.55 * k, 0.78 * k, 0.25 * k, k, 0], 0.475 * k]] as [string, number, [number, number, number, number, number], number?][]);
      for (const [how, k, at, seat] of plays) await t.test(`${wire}: ${how}`, () => {
        const views = new HumanViews(), m = most[how] ??= [Infinity, -Infinity, Infinity, -Infinity];
        views.setTemplates([tpl]);
        try {
          let struck = 0; const skins = new Map<Arm, ReturnType<typeof skinOf>>();
          for (let i = 0; i < 60; i++) {
            const seconds = 40 + i / 10;
            views.setFrame([{ id: 'b.7', p: [0, 0, 0], yaw: 0, walk: 0, walkDist: 0, activity: 'play-music', instrument: 'piano', playedAt: at, baseActivity: seat ? 'sit' : 'idle', ...(seat ? { seatHeight: seat } : {}) } as never], seconds); views.render(1);
            const root = views.bodyObject('b.7')!; root.updateMatrixWorld(true);
            const v = [...(views as unknown as { views: Map<string, { arms: Arm[] }> }).views.values()][0], press = pianoHands(root.name, seconds);
            for (const arm of v.arms) {
              const hand = press[arm.side > 0 ? 0 : 1], p = new THREE.Vector3(); let over = Infinity, depth = 0;
              for (const { mesh, points } of skins.get(arm) ?? skins.set(arm, skinOf(root, arm)).get(arm)!) for (const n of points) {
                mesh.getVertexPosition(n, p).applyMatrix4(mesh.matrixWorld); const on = (p.x * Math.cos(at[4]) + p.z * Math.sin(at[4]) - at[0]) / k; if (Math.abs(on) > 0.08) continue;
                const d = p.y - at[1] - (on >= 0.005 && on <= 0.075 ? 0.025 : 0.0125) * k; if (d < over) { over = d; depth = on; }
              }
              m[0] = Math.min(m[0], over); m[1] = Math.max(m[1], over); m[2] = Math.min(m[2], depth); m[3] = Math.max(m[3], depth);
              if (hand.press > 0.95) { struck++; assert.ok(over < 0.006, `a struck key: the hand is ${(over * 1000).toFixed(1)} mm over it at ${seconds.toFixed(2)} s`); }
              assert.ok(over > 0 && over < 0.035, `the hand is ${(over * 1000).toFixed(1)} mm over the keys at ${seconds.toFixed(2)} s`);
            }
          }
          assert.ok(struck > 3, `${struck} strikes seen`);
        } finally { views.clear(); }
      });
    }
  } finally { setHumanGround(null); for (const [how, m] of Object.entries(most)) t.diagnostic(`${how}: the hand ${(m[0] * 1000).toFixed(1)} to ${(m[1] * 1000).toFixed(1)} mm over the keys, there, ${(m[2] * 1000).toFixed(0)} to ${(m[3] * 1000).toFixed(0)} mm from their middle`); }
});
