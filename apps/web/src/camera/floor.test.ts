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
  assert.deepEqual(floorNow(talk, {}, [m('l', 'listener'), m('s', 'speaker')], none, none), { holders: ['s'], all: [], kept: true });
  assert.deepEqual(floorNow(panel, {}, [m('a', 'speaker'), m('b', 'speaker')], (l) => (l === 'floor' ? ['b'] : []), none).holders, ['b']);
  assert.deepEqual(floorNow(panel, {}, [m('a', 'speaker')], none, none), { holders: [], all: [], kept: true });
  assert.deepEqual(floorNow(toast, { raised: false }, [m('p', 'proposer'), m('g', 'guest')], none, (l) => (l === 'mic' ? ['g'] : [])).holders, ['g']);
});

test('whose turn it is, by the role\'s name or by `is`; those whose part is on perform together', () => {
  const chess = floorRule(entry('games/chess_table'))!, draughts = floorRule(entry('games/checkers_table'))!, dance = floorRule(entry('together/dance_floor'))!;
  assert.deepEqual(floorNow(chess, { turn: 'black' }, [m('w', 'white'), m('b', 'black')], none, none).holders, ['b']);
  assert.deepEqual(floorNow(draughts, { turn: 'dark' }, [m('d', 'dark'), m('l', 'light')], none, none).holders, ['d']);
  const two = [m('d', 'dj'), m('x', 'dancer')];
  assert.deepEqual(floorNow(dance, { playing: true }, two, none, none), { holders: [], all: ['d', 'x'], kept: false });
  assert.deepEqual(floorNow(dance, { playing: false }, two, none, none).all, []);
});

test('a face that shows words is a sign; an entry with no floor has no rule; the page\'s copy says the same', () => {
  const talk = floorRule(entry('hall/screen_lecture'))!;
  assert.deepEqual(talk.signs, [{ fields: [34, 35], at: [0, 2.4, -3.175], w: 3.12, h: 1.755, yaw: 0, pitch: 0 }]);
  assert.equal(floorRule(entry('together/hug')), undefined);
  assert.deepEqual(floorRule({ floor: talk }), talk);
});

const Q = 2 ** 30;
const node = (id: string, kind: string, extra: Partial<NodeRec> = {}): NodeRec => ({ id, kind, parent: 'ground', slot: null, pos: [0, 0, 0], rot: [Q, 0, 0, 0], at: null, ...extra });
const part = (n: number, nodes: NodeRec[], extra: Partial<PartRec> = {}): PartRec => ({ number: n, from: n * 1e6, to: (n + 1) * 1e6, nodes, removed: [], samples: [], hash: true, ...extra });
const crew = (role: string, body: string) => ({ role, body, soul: `soul-${body}`, link: `l-${body}`, intent: null }) as never;
const bytes = (path: string) => new TextEncoder().encode(JSON.stringify(entry(path)));

test('the world facts: a floor that passes, a slide that changes', () => {
  setKindEntries(new Map([['eden:panel_table', bytes('hall/panel_table')], ['eden:screen_lecture', bytes('hall/screen_lecture')]]));
  const f = new WorldFacts(), body = (id: string, links: [string, string][] = []) => node(id, 'souls:body@1', { soul: `soul-${id}`, ...(links.length ? { links } : {}) });
  const table = node('p', 'eden:panel_table@1', { fields: { 2: 2 }, crewMembers: [crew('speaker', 'a'), crew('speaker', 'b')] });
  f.snapshot({ removed: [], nodes: [node('ground', 'eden:ground@1', { parent: null }), body('a', [['eden:floor', 'p']]), body('b'), table] } as never);
  assert.deepEqual(f.floor('p')!.holders, ['a']);
  f.part(part(1, [body('a'), body('b', [['eden:floor', 'p']])]));
  assert.deepEqual(f.floor('p')!.holders, ['b']);
  // (a quarter turn about the vertical: the screen behind the lectern stands at -x, facing +x)
  const turned = { pos: [10_000_000, 0, 0] as [number, number, number], rot: [Math.round(Q * Math.SQRT1_2), 0, Math.round(Q * Math.SQRT1_2), 0] as [number, number, number, number] };
  const talk = (shown: number) => node('t', 'eden:screen_lecture@1', { ...turned, fields: { 2: 2, 35: shown }, texts: { 34: 'one' }, crewMembers: [crew('speaker', 'a')] });
  f.part(part(2, [talk(1)]));
  const one = f.floor('t')!.signs[0];
  assert.ok(Math.abs(one.at[0] - 6.825) < 1e-3 && Math.abs(one.at[1] - 2.4) < 1e-3 && one.out[0] > .999, JSON.stringify(one));
  f.part(part(3, [body('b')])); assert.equal(f.floor('t')!.signs[0].page, one.page);
  f.part(part(4, [], { happened: [{ at: 4e6, node: 't', field: 35, to: 2 }] })); const two = f.floor('t')!.signs[0].page; assert.notEqual(two, one.page);
  f.part(part(5, [talk(2)])); assert.equal(f.floor('t')!.signs[0].page, two, 'its record then says the same: no second change');
  f.part(part(6, [], { happened: [{ at: 6e6, node: 't', field: 34, to: NaN }] })); assert.notEqual(f.floor('t')!.signs[0].page, two);
  assert.equal(f.floor('a'), null);
});

test('a table as a world sends it: no crew, its players and whose turn it is are links to Souls; the members are read from the role\'s links', () => {
  setKindEntries(new Map([['eden:card_table', bytes('games/card_table')]]));
  const f = new WorldFacts(), soul = (id: string) => node(`soul-${id}`, 'souls:soul@1', { parent: null }), body = (id: string) => node(id, 'souls:body@1', { soul: `soul-${id}` });
  const table = (turn: string) => node('p', 'eden:card_table@1', { fields: { 28: 52, 29: 'eden:playing', 30: 0 }, links: [['eden:player', 'soul-a'], ['eden:player', 'soul-b'], ['eden:turn', `soul-${turn}`]] });
  f.snapshot({ removed: [], nodes: [node('ground', 'eden:ground@1', { parent: null }), soul('a'), soul('b'), body('a'), body('b'), table('a'), node('s', 'eden:floor_lamp@1', {})] } as never);
  assert.deepEqual(f.withFloor(), ['p']);
  assert.deepEqual([f.floor('p')!.holders, f.floor('p')!.members, f.floor('p')!.started], [['a'], [{ body: 'a', role: 'player' }, { body: 'b', role: 'player' }], true]);
  f.part({ from: 0, to: 1, nodes: [table('b')], removed: [], samples: [] } as never);
  assert.deepEqual(f.floor('p')!.holders, ['b']);
});
