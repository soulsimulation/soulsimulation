// #10938: who has the floor, read from each kind's own entry and the world's published facts. The kinds are content: the code under test names none.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { setKindEntries } from '../v2-engine/kind-entries.ts';
import type { NodeRec, PartRec } from '../v2-engine/source/source.ts';
import { floorNow, floorRule } from './floor.ts';
import { WorldFacts } from './world-facts.ts';

const entry = (path: string) => JSON.parse(readFileSync(new URL(`../../../../content/kinds/${path}.json`, import.meta.url), 'utf8'));
const none = () => [] as string[];
const m = (body: string, role: string) => ({ body, role });

test('a role has the floor, a link passes it, a thing in the hand gives it', () => {
  const talk = floorRule(entry('hall/screen_lecture'))!, panel = floorRule(entry('hall/panel_table'))!, toast = floorRule(entry('celebration/toast'))!;
  assert.deepEqual(floorNow(talk, {}, [m('l', 'listener'), m('s', 'speaker')], none, none), ['s']);
  assert.deepEqual(floorNow(panel, {}, [m('a', 'speaker'), m('b', 'speaker')], (l) => (l === 'floor' ? ['b'] : []), none), ['b']);
  assert.deepEqual(floorNow(panel, {}, [m('a', 'speaker')], none, none), []);
  assert.deepEqual(floorNow(toast, { raised: false }, [m('p', 'proposer'), m('g', 'guest')], none, (l) => (l === 'mic' ? ['g'] : [])), ['g']);
  assert.deepEqual(floorNow(toast, { raised: true }, [m('p', 'proposer'), m('g', 'guest')], none, (l) => (l === 'mic' ? ['g'] : [])), [], 'all raise their glass: nobody has it alone');
});

test('whose turn it is, by the role\'s name or by `is`; where all only perform there is no floor', () => {
  const chess = floorRule(entry('games/chess_table'))!, draughts = floorRule(entry('games/checkers_table'))!;
  assert.deepEqual(floorNow(chess, { turn: 'black' }, [m('w', 'white'), m('b', 'black')], none, none), ['b']);
  assert.deepEqual(floorNow(draughts, { turn: 'dark' }, [m('d', 'dark'), m('l', 'light')], none, none), ['d']);
  for (const k of ['together/dance_floor', 'together/hug']) assert.equal(floorRule(entry(k)), undefined, k);
});

test('the page\'s copy of an entry says the same', () => {
  const talk = floorRule(entry('hall/screen_lecture'))!;
  assert.deepEqual(floorRule({ floor: talk }), talk);
});

const Q = 2 ** 30;
const node = (id: string, kind: string, extra: Partial<NodeRec> = {}): NodeRec => ({ id, kind, parent: 'ground', slot: null, pos: [0, 0, 0], rot: [Q, 0, 0, 0], at: null, ...extra });
const part = (n: number, nodes: NodeRec[], extra: Partial<PartRec> = {}): PartRec => ({ number: n, from: n * 1e6, to: (n + 1) * 1e6, nodes, removed: [], samples: [], hash: true, ...extra });
const crew = (role: string, body: string) => ({ role, body, soul: `soul-${body}`, link: `l-${body}`, intent: null }) as never;
const bytes = (path: string) => new TextEncoder().encode(JSON.stringify(entry(path)));

test('the world facts: a floor that passes', () => {
  setKindEntries(new Map([['eden:panel_table', bytes('hall/panel_table')]]));
  const f = new WorldFacts(), body = (id: string, links: [string, string][] = []) => node(id, 'souls:body@1', { soul: `soul-${id}`, ...(links.length ? { links } : {}) });
  const table = node('p', 'eden:panel_table@1', { fields: { 2: 2 }, crewMembers: [crew('speaker', 'a'), crew('speaker', 'b')] });
  f.snapshot({ removed: [], nodes: [node('ground', 'eden:ground@1', { parent: null }), body('a', [['eden:floor', 'p']]), body('b'), table] } as never);
  assert.deepEqual(f.floor('p')!.holders, ['a']);
  f.part(part(1, [body('a'), body('b', [['eden:floor', 'p']])]));
  assert.deepEqual(f.floor('p')!.holders, ['b']);
  assert.equal(f.floor('a'), null);
});

test('a table as a world sends it: no crew, its players and whose turn it is are links to Souls; the members are read from the role\'s links', () => {
  setKindEntries(new Map([['eden:card_table', bytes('games/card_table')]]));
  // (a Soul's own node is not public: the end names it, its body says whose it is)
  const f = new WorldFacts(), body = (id: string) => node(id, 'souls:body@1', { soul: `soul-${id}-0` });
  const table = (turn: string) => node('p', 'eden:card_table@1', { fields: { 28: 52, 29: 'eden:playing', 30: 0 }, links: [['eden:player', 'a.0'], ['eden:player', 'b.0'], ['eden:turn', `${turn}.0`]] });
  f.snapshot({ removed: [], nodes: [node('ground', 'eden:ground@1', { parent: null }), body('a'), body('b'), table('a'), node('s', 'eden:floor_lamp@1', {})] } as never);
  assert.deepEqual(f.withFloor(), ['p']);
  assert.deepEqual([f.floor('p')!.holders, f.floor('p')!.members, f.floor('p')!.started], [['a'], [{ body: 'a', role: 'player' }, { body: 'b', role: 'player' }], true]);
  f.part({ from: 0, to: 1, nodes: [table('b')], removed: [], samples: [] } as never);
  assert.deepEqual(f.floor('p')!.holders, ['b']);
});
