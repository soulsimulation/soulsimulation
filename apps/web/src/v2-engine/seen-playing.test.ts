// #11931: whoever plays an instrument alone is drawn playing it: the world says so by the thing's `player` link and its `music`, live and
// in a look back, whose links are read from the bundle.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { kitWhen } from '../../../../packages/generators/src/kit.ts';
import { CreatorKinds, kindDef } from './creator-kinds.ts';
import { entityId } from './entity-id.ts';
import { setKindEntries } from './kind-entries.ts';
import type { LayerLike } from './world-state.ts';
import { sampleTake } from '../../../../mars/viewer/engine/take/replay.ts';
import type { Take } from '../../../../mars/viewer/engine/take/types.ts';
import { V2Bridge, entityOf } from './bridge.ts';
import { nodeRec, linksIn, withLinks } from './history-nodes.ts';
import { publicLinks, type NodeRec } from './source/source.ts';
import { nativeId } from './source/carry-fields.ts';
import { V2History } from './history.ts';
import type { Seeked } from './history-worker.ts';
import { TICK_US } from './takes.ts';
import { contentKinds } from './step-stretch.ts';
import { setKindFields } from './world-state.ts';


setKindFields(contentKinds().state as never);
const Q = 2 ** 30, S = 1_000_000, T0 = 1_000_000_000_000, MUSIC = 28;
const id = (n: number) => [new Uint8Array(16), n], name = (n: number) => nativeId(id(n)), everyone = new Map([[1, 1]]);
const raw = (n: number, kind: string, parent: number | null, at: number[], music?: string) => new Map<number, unknown>([[1, id(n)], [2, kind], ...(parent === null ? [] : [[3, id(parent)]] as [number, unknown][]),
  [6, new Map<number, unknown>(music ? [[MUSIC, music]] : [])], [7, new Map<number, unknown>([[2, at], [3, [Q, 0, 0, 0]]])], [8, new Map([[1, T0]])]]);
const PLACE = 0, BODY = 1, THING = 2, SOUL = 7;
const thing = (kind: string, music: string) => raw(THING, kind, PLACE, [0, 0, 0], music), body = () => ({ ...nodeRec(raw(BODY, 'souls:body@1', PLACE, [0, 0, 900_000])), soul: `soul-${'00'.repeat(16)}-${SOUL}` });
/** A kind's `player` link is from the Soul, as the world writes it: its other end is no body. */
const link = (type = 'eden:player@1', audience: unknown = everyone, by = SOUL) => new Map<number, unknown>([[1, type], [2, [id(by), id(THING)]], [3, 0], [4, audience]]);
const entity = entityOf(name(BODY));
type Drawn = { activity?: string; state?: { instrument?: string; heardAtThing?: boolean } };
const shown = (chunks: readonly { take: unknown; fromTick: number; toTick: number }[], at: number) => {
  const tick = at / TICK_US, c = [...chunks].reverse().find((x) => x.fromTick <= tick && tick < x.toTick)!; assert.ok(c, `a take holds ${(at - T0) / S} s`);
  const e = sampleTake(c.take as Take, (at - c.fromTick * TICK_US) / S).entities, [drawn] = Object.entries(e).flatMap(([k, x]) => (k.startsWith(entity) ? [x as unknown as Drawn] : [])); assert.ok(drawn);
  assert.equal(drawn.state?.heardAtThing ?? false, drawn.activity === 'play-music', 'drawn playing: heard at the thing');
  return [drawn.activity, drawn.state?.instrument ?? null];
};

/** The live page: the thing plays and has its player from `on` to `off`. */
function live(kind: string, on = 2, off = 6, more: (s: number) => object = () => ({}), type = 'eden:player', by = SOUL) {
  const bridge = new V2Bridge({ rulesVersion: 'test/1' }), give = (m: object) => bridge.receive(m as never);
  const rec = (playing: boolean): NodeRec => ({ ...nodeRec(thing(kind, playing ? 'calm' : 'silent')), ...(playing ? { links: [[type, name(by)]] } : {}) });
  give({ t: 'snapshot', s: { nodes: [nodeRec(raw(PLACE, 'souls:place@1', null, [0, 0, 0])), body(), rec(false)], removed: [] } });
  for (let s = 0; s < 10; s += 0.5) give({ t: 'part', p: { number: s * 2, from: T0 + s * S, to: T0 + (s + 0.5) * S, nodes: s === on ? [rec(true)] : s === off ? [rec(false)] : [], removed: [], samples: [], ...more(s) } });
  return (s: number) => shown(bridge.view.takes.chunks as never, T0 + s * S);
}

test('a player is drawn playing while the music sounds, and rests when it stops', () => {
  for (const [kind, instrument] of [['eden:drum_kit@1', 'drums'], ['eden:piano@1', 'piano'], ['eden:keyboard_stand@1', 'piano'], ['eden:music_stand_violin@1', 'violin'], ['eden:music_stand_cello@1', 'cello'], ['eden:music_stand_viola@1', 'viola']]) {
    const at = live(kind);
    assert.deepEqual([at(1), at(4), at(8)], [['idle', null], ['play-music', instrument], ['idle', null]], kind);
  }
  assert.deepEqual(live('eden:drum_kit@1', 2, 6, undefined, undefined, BODY)(4), ['play-music', 'drums'], 'a link from the body itself');
  assert.deepEqual(live('eden:drum_kit@1', 2, 6, undefined, undefined, 8)(4), ['idle', null], 'somebody else plays');
});

test('whoever sits down to an instrument plays it, one the page has no pose for with both hands at it; another link is no player', () => {
  // (a creator's own kinds come with their entry, which says which field is their music)
  const own = (kind: string) => [{ ...nodeRec(raw(8, 'souls:kind@1', null, [0, 0, 0])), defines: kind, entry: new TextEncoder().encode(JSON.stringify({ state: { music: { n: MUSIC } } })) }];
  for (const [kind, instrument] of [['eden:guitar_stool@1', 'guitar'], ['town:moon_guitar@a1', 'guitar'], ['town:grandmothers_harp@a1', 'piano']]) {
    const at = live(kind, 2, 6, (s) => (s === 0 && kind.startsWith('town:') ? { nodes: own(kind) } : {}), kind.replace(/:.*/, ':player'));
    assert.deepEqual([at(1), at(4), at(8)], [['idle', null], ['play-music', instrument], ['idle', null]], kind);
  }
  assert.deepEqual(live('eden:piano@1', 2, 6, undefined, 'eden:listener')(4), ['idle', null]);
});

const atRoot = (path: string) => readFileSync(new URL('../../../../' + path, import.meta.url));
type Kit = { name: string; ref: string; make: { args: { shapes: { when?: string }[] } } };
const there = (def: unknown, state?: Record<string, unknown>) => (def as Kit).make.args.shapes.filter((x) => kitWhen(x.when, {}, state)).length;

test('there is one guitar: the one that leans at the stool is not there while it is played', () => {
  const d = kindDef('eden:guitar_stool@1', readFileSync(new URL('../../../../content/kinds/music/guitar_stool.json', import.meta.url)), true)!;
  const parts = (state?: Record<string, unknown>) => there(d.def, state);
  assert.deepEqual([undefined, {}, { music: 'silent' }, { music: 'calm' }, { music: 'happy' }, { music: 'sad' }].map(parts), [10, 10, 10, 5, 5, 5]);
});

test('and in a scene of before, whose copy of the thing knows no such change; a copy that differs stays as it is', () => {
  const template = JSON.parse(String(atRoot('worlds/templates/eden-2026.json'))) as { batches: { ops: { op: string; def?: Kit }[] }[] };
  const old = template.batches.flatMap((b) => b.ops).find((o) => o.op === 'define' && o.def?.name === 'eden-guitar-stool')!.def!;
  const ref = old.name + '@1', other = structuredClone(old); (other.make.args.shapes[0] as { r?: number }).r = 0.2;
  setKindEntries(new Map([['eden:guitar_stool', atRoot('content/kinds/music/guitar_stool.json')]]));
  try {
    for (const [copy, playing] of [[old, 5], [other, 10]] as const) {
      const k = new CreatorKinds(), models = new Map<string, unknown>([[ref, copy]]), entities = new Map<string, { id: string; def: string; state?: Record<string, unknown> }>([['e_0001', { id: 'e_0001', def: ref }]]);
      const layer = { seq: 1, model: { entities, defs: models, resolvedDef: (r: string) => models.get(r) } };
      const seen = (music: string) => {
        // (the scene's own stool, and one a creator put there since, which has no copy of its own and borrows the scene's)
        const own = { ...nodeRec(thing('eden:guitar_stool@1', music)), origin: 'e_0001', def: ref }, put = nodeRec(raw(4, 'eden:guitar_stool@1', PLACE, [3_000_000, 0, 0], music));
        k.apply([nodeRec(raw(PLACE, 'souls:place@1', null, [0, 0, 0])), own, put] as never, []);
        const d = k.next(layer as unknown as LayerLike, 0);
        for (const m of (d?.diff.defs ?? []) as Kit[]) models.set(m.ref, m);
        for (const e of (d?.diff.upserts ?? []) as { id: string; def: string }[]) entities.set(e.id, e);
        if (d) layer.seq = d.seq;
        return [own, put].flatMap((n, i) => { const e = entities.get(i ? entityId(n.id) : 'e_0001')!; return [there(models.get(e.def), e.state ?? {}), there(models.get(e.def), k.stateOf(n as never, e, (x) => models.get(x)))]; });
      };
      // (each as it is drawn now, and as a look back draws it)
      assert.deepEqual([seen('silent'), seen('calm'), seen('silent')], [10, playing, 10].map((n) => [n, n, n, n]));
    }
  } finally { setKindEntries(new Map()); }
});

test('a guitar in the hand is drawn there, also when it names its player', () => {
  const held = { ...nodeRec(raw(3, 'eden:guitar@1', BODY, [0, 0, 0], 'calm')), links: [['eden:player', name(SOUL)]] };
  const at = live('eden:stool@1', 1, 9, (s) => (s === 4 ? { nodes: [held] } : s === 6 ? { removed: [held.id] } : {}), 'eden:listener');
  assert.deepEqual([at(3), at(5), at(8)], [['idle', null], ['idle', null], ['idle', null]]);
});

test('a step, a move of its own and a thing in its hand come first, and it plays on after them', () => {
  const walks = live('eden:piano@1', 1, 9, (s) => (s >= 4 && s < 6 ? { samples: [0, 0.25].map((d) => [name(BODY), name(PLACE), null, T0 + (s + d) * S, 0, 0, 900_000 + (s + d - 4) * 1_000_000]) } : {}));
  assert.deepEqual([walks(3)[0], walks(5)[0], walks(8)[0]], ['play-music', 'walk', 'play-music']);
  const waves = live('eden:piano@1', 1, 9, (s) => (s === 4 ? { moves: [{ body: name(BODY), name: 'souls:wave@1', start: T0 + 4 * S, ends: [T0 + 6 * S] }] } : {}));
  assert.deepEqual([waves(3)[0], waves(5)[0], waves(8)[0]], ['play-music', 'wave', 'play-music']);
  const cup = nodeRec(raw(3, 'eden:cup@1', BODY, [0, 0, 0])), holds = live('eden:piano@1', 1, 9, (s) => (s === 4 ? { nodes: [cup] } : s === 6 ? { removed: [cup.id] } : {}));
  assert.deepEqual([holds(3)[0], holds(5)[0], holds(8)[0]], ['play-music', 'idle', 'play-music']);
});

/** A bundle's links: made at 2 s and unmade at 6 s, or written in the state it begins with. */
const bundle = (written: boolean, off = 6, l = link()) => new Map<number, unknown>([[5, new Map([[2, written ? [[id(9), l]] : []]])], [6, new Map([[8, [
  ...(written ? [] : [new Map<number, unknown>([[2, T0 + 2 * S], [7, [new Map<number, unknown>([[1, 5], [2, id(9)], [3, l.get(1)], [4, l.get(2)], [5, 0], [6, l.get(4)]])]]])]),
  new Map<number, unknown>([[2, T0 + off * S], [7, [new Map<number, unknown>([[1, 6], [2, id(9)]])]]])]]])]]);

/** The links of the thing alone, over a bundle. */
const ofThing = (b: unknown) => linksIn(b).filter(([, node]) => node === name(THING)).map(([at, , l]) => [at, l]);

test('a kind\'s own links are read from a bundle\'s public ones, at both ends, as the live page reads a record\'s', () => {
  const plays = [['eden:player', name(SOUL)]];
  assert.deepEqual(ofThing(bundle(false)), [[T0 + 2 * S, plays], [T0 + 6 * S, []]]);
  assert.deepEqual(ofThing(bundle(true)), [[0, plays], [T0 + 6 * S, []]]);
  assert.deepEqual(linksIn(bundle(true)).filter(([, node]) => node === name(SOUL)), [[0, name(SOUL), [['eden:player', name(THING)]]], [T0 + 6 * S, name(SOUL), []]], 'the other end');
  for (const l of [link('souls:player@1'), link('souls:member@1'), link('eden:player@1', new Map([[1, 2]]))]) assert.deepEqual(linksIn(bundle(true, 6, l)), [], 'the world\'s own, and one not for everyone');
  assert.deepEqual(publicLinks([[null, 'eden:player@1', id(SOUL), everyone]], nativeId), plays);
  for (const end of [SOUL, THING]) {
    const gone = bundle(true), change = ((gone.get(6) as Map<number, unknown[]>).get(8)![0] as Map<number, unknown[]>).get(7)![0] as Map<number, unknown>; change.set(1, 2); change.set(2, id(end));
    assert.deepEqual(ofThing(gone), [[0, plays], [T0 + 6 * S, []]], 'one end taken away');
  }
  assert.deepEqual([linksIn(null), linksIn(new Map())], [[], []]);
});

/** A look back over the ten seconds of a bundle in which the music begins at 2 s and never says that it stops. */
async function past(written: boolean) {
  (globalThis as { location?: unknown }).location ??= { href: 'http://fixture.invalid/w/history/' };
  const nodes = [nodeRec(raw(PLACE, 'souls:place@1', null, [0, 0, 0])), body(), nodeRec(thing('eden:drum_kit@1', written ? 'calm' : 'silent'))];
  const told = written ? [] : [{ at: T0 + 2 * S, nodes: [nodeRec(thing('eden:drum_kit@1', 'calm'))], removed: [], samples: [] }];
  const with_ = withLinks(linksIn(bundle(written)), T0, nodes, told, (at, list) => ({ at, nodes: list, removed: [], samples: [] }));
  const w = { onmessage: null as null | ((e: MessageEvent) => void), postMessage(m: { seq: number; at: number }) {
    const s: Seeked = { seq: m.seq, at: m.at, start: T0, length: 10 * S, next: null, nodes: with_.nodes, samples: [], timeline: { from: T0, transitions: with_.transitions } };
    queueMicrotask(() => w.onmessage?.({ data: { t: 'seeked', s } } as MessageEvent));
  }, terminate() {} };
  const back = new V2History('/s/x/history/', () => w as unknown as Worker, { rulesVersion: 'test/1' });
  return async (from: number) => { const chunks = await back.chunks((T0 + from * S) / TICK_US, (T0 + 9 * S) / TICK_US, 40); return (s: number) => shown(chunks as never, T0 + s * S); };
}

test('a look back shows it too, from wherever it begins, and until the player leaves, also when the thing says nothing of it', async () => {
  const seek = await past(false), all = await seek(0);
  assert.deepEqual([all(1), all(4), all(8)], [['idle', null], ['play-music', 'drums'], ['idle', null]]);
  const later = await seek(4), back = await seek(0);
  assert.deepEqual([later(5), later(8), back(1), back(5)], [['play-music', 'drums'], ['idle', null], ['idle', null], ['play-music', 'drums']]);
  const begun = await (await past(true))(0);
  assert.deepEqual([begun(1), begun(8)], [['play-music', 'drums'], ['idle', null]], 'playing already as the bundle begins');
});
