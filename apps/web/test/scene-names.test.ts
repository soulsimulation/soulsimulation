// #10946: what a scene is called: the first line of the rule whose fact is known; public facts only.
import test from 'node:test';
import assert from 'node:assert/strict';
import { distinctNames, doingWords, peopleWords, sceneName, SceneReader, sharedWords, type SceneFacts } from '../src/camera/scene-names.ts';
import type { NodeRec } from '../src/v2-engine/source/source.ts';
const who = (...names: (string | null)[]) => names.map((name, i) => ({ id: `e${i}`, name }));
const name = (f: SceneFacts) => { const n = sceneName(f); return [n.name, n.detail]; };

test('the rule, line by line', () => {
  assert.deepEqual(name({ people: who('Ravi', 'Tamsin', 'A', 'B', 'C', 'D', 'E'), shared: 'Dance', place: 'The lake pavilion' }), ['Dance at the lake pavilion', 'Ravi, Tamsin and 5 others']);
  assert.deepEqual(name({ people: who('Pia', 'Noor', 'Sam', 'X', 'Y'), shared: 'Story circle' }), ['Story circle', 'Pia, Noor, Sam and 2 others']);
  assert.deepEqual(name({ people: who('Kit', 'Oona', 'Bram'), shared: 'Carry', load: { what: 'a beam', to: 'the workshop' } }), ['Carrying a beam', 'For the workshop · Kit, Oona and Bram']);
  assert.deepEqual(name({ people: who('Lena', 'Hugo'), aboard: 'Balloon' }), ['Balloon ride', 'Lena and Hugo']);
  assert.deepEqual(name({ people: who('Bo', 'Cass', 'Mira'), thing: 'Supper table', talk: true }), ['Supper table', 'Talking · Bo, Cass and Mira']);
  assert.deepEqual(name({ people: who('Juno', 'Otis'), talk: true, place: 'the oak', near: true }), ['Juno and Otis talking', 'Near the oak']);
  assert.deepEqual(name({ people: who('Marguerite'), doing: 'painting', place: 'Greenhouse' }), ['Marguerite painting', 'Greenhouse']);
  assert.deepEqual(name({ people: who('Ada'), thing: 'Long table', doing: 'sitting', idle: true, place: 'Kitchen' }), ['Ada at Long table', 'Kitchen']);
  assert.deepEqual(name({ people: who('Wren'), doing: 'standing', idle: true, place: 'South lawn' }), ['Wren, standing', 'South lawn']);
  assert.deepEqual(name({ people: who('Kit', 'Oona') }), ['Kit and Oona', '']);
});
test('one alone: what is done, else the thing it is done at, else only how somebody stands there', () => {
  assert.deepEqual(name({ people: who('Ada'), thing: 'Easel', bare: true, doing: 'painting', idle: false, place: 'East end' }), ['Ada painting', 'At the easel']);
  assert.deepEqual(name({ people: who('Ada'), thing: 'Easel', bare: true, doing: 'standing', idle: true, place: 'East end' }), ['Ada at the easel', 'East end']);
  assert.deepEqual(name({ people: who('Ada'), thing: 'Easel', bare: true, doing: 'standing', idle: true, talk: true }), ['Ada at the easel', '']);
  assert.deepEqual(name({ people: who('Ada'), thing: 'Bed', bare: true, doing: 'sleeping', idle: true }), ['Ada sleeping', 'At the bed']);
  assert.deepEqual(name({ people: who('Ada'), doing: 'standing', idle: true, talk: true, place: 'Bar' }), ['Ada speaking', 'Bar']);
  assert.deepEqual(doingWords('operate'), { doing: 'standing', idle: true }, 'a hand on a thing is no deed');
});
test('a talk names everybody up to three, from four on two; the second line never says it again', () => {
  const talk = (...n: string[]) => name({ people: who(...n), talk: true, place: 'Bar' });
  assert.deepEqual(talk('Nell', 'Tobin'), ['Nell and Tobin talking', 'Bar']); assert.deepEqual(talk('Nell', 'Tobin', 'Ada'), ['Nell, Tobin and Ada talking', 'Bar']);
  assert.deepEqual(talk('Nell', 'Tobin', 'Ada', 'Bo'), ['Nell, Tobin and 2 others talking', 'Bar']); assert.deepEqual(talk('Nell', 'Tobin', 'Ada', 'Bo', 'Cass'), ['Nell, Tobin and 3 others talking', 'Bar']);
  assert.deepEqual(name({ people: who('Bo', 'Cass'), thing: 'Camp fire', place: 'Camp fire' }), ['Camp fire', 'Bo and Cass']); assert.deepEqual(name({ people: who('Bo'), thing: 'Camp fire', place: 'Camp fire' }), ['Bo at Camp fire', '']);
});
test('a thing without a name is told by its kind, and one still being walked to is not "at"', () => {
  assert.deepEqual(name({ people: who('Bo'), thing: 'Bench', bare: true, doing: 'sitting', idle: true, place: 'Campfire clearing' }), ['Bo at the bench', 'Campfire clearing']);
  assert.deepEqual(name({ people: who('Ada'), thing: 'Easel', bare: true, going: true, doing: 'walking', idle: false }), ['Ada walking', 'Going to the easel']);
});
test('nothing known: how many, never a number of a scene; names still unknown do not hide the rest', () => {
  assert.deepEqual(name({ people: who(null, null) }), ['Two Souls', '']);
  assert.deepEqual(name({ people: who(null), doing: 'standing', idle: true }), ['A Soul, standing', '']);
});
test('a private conversation is called by its people and nothing more', () => {
  assert.deepEqual(name({ people: who('Ada', 'Bo'), private: true, talk: true, thing: 'Supper table', place: 'Kitchen', doing: 'eating', shared: 'Dance' }), ['Ada and Bo', '']);
  const reader = new SceneReader((n) => n), nodes = new Map([['a', { id: 'a', kind: 'souls:body', name: 'Ada', soul: 's1', links: [['souls:reserves', 't']] }], ['b', { id: 'b', kind: 'souls:body', name: 'Bo', soul: 's2' }], ['t', { id: 't', kind: 'x:table', placeName: 'Secret table', creatorNamed: true }]]) as unknown as Map<string, NodeRec>;
  const facts = reader.facts(['a', 'b'], { nodes, at: () => ({ p: [0, 0, 0], activity: 'sit' }), mine: () => false, talk: true, private: true, past: false, now: 1e6 });
  assert.deepEqual(Object.keys(facts).sort(), ['people', 'private'], 'nothing else of it is even read');
});
test('a name of people is made again when somebody joins; one of a thing or a deed stays', () => {
  const two = sceneName({ people: who('Bo', 'Cass'), talk: true }), three = sceneName({ people: who('Bo', 'Cass', 'Mira'), talk: true });
  assert.match(three.name, /Mira/); assert.notEqual(two.sig, three.sig);
  const at = (...n: string[]) => sceneName({ people: who(...n), thing: 'Supper table' }); assert.equal(at('Bo', 'Cass').name, at('Bo', 'Cass', 'Mira').name); assert.equal(at('Bo', 'Cass').sig, at('Bo', 'Cass', 'Mira').sig); assert.match(at('Bo', 'Cass', 'Mira').detail, /Mira/);
});
test('people: the viewer\'s own first, four at most by name, fewer beside a long name', () => {
  assert.equal(peopleWords([{ id: 'a', name: 'Ada' }, { id: 'b', name: 'Bo', mine: true }]), 'Bo and Ada');
  assert.equal(peopleWords(who('A', 'B', 'C', 'D')), 'A, B, C and D');
  assert.equal(peopleWords(who('A', 'B', 'C', 'D', 'E')), 'A, B, C and 2 others');
  assert.equal(peopleWords(who('A', 'B', 'C', 'D', 'E'), 'Carrying the ridge beam for it'), 'A, B and 3 others');
  assert.equal(peopleWords(who('Bo', null)), 'Bo and 1 other');
});
test('a talk within a larger company: the place is what one sees; the two who talk are not said to be all', () => {
  const p = who('Ada', 'Bo', 'Cass', 'Dov', 'Eli').map((x, i) => ({ ...x, ...(i > 1 ? { beside: true } : {}) }));
  assert.deepEqual(name({ people: p, talk: true, place: 'Campfire' }), ['Campfire', 'Talking · Ada, Bo, Cass and 2 others']); assert.deepEqual(name({ people: p.slice(0, 3), talk: true, place: 'Bar' }), ['Ada and Bo talking', 'Bar']);
  assert.deepEqual(name({ people: who('Ada', 'Bo', 'Cass', 'Dov'), place: 'Campfire', doing: 'sitting', idle: true }), ['Campfire', 'Ada, Bo, Cass and Dov']); assert.deepEqual(name({ people: p, talk: true, private: true, place: 'Campfire' }), ['Ada, Bo and 3 others', '']);
});
test('a deed names only those who do it, a talk only those who spoke; the others are with them', () => {
  const p = (does: (string | null)[], spoke: number[] = []) => who('Ada', 'Bo', 'Cy').slice(0, does.length).map((x, i) => ({ ...x, ...(does[i] ? { does: does[i]! } : {}), ...(spoke.includes(i) ? { spoke: true } : {}) }));
  assert.deepEqual(name({ people: p(['painting', 'reading']), doing: 'painting', idle: false, place: 'Bar' }), ['Ada painting', 'With Bo · Bar']);
  assert.deepEqual(name({ people: p(['painting', 'painting']), doing: 'painting', idle: false, place: 'Bar' }), ['Ada and Bo painting', 'Bar']);
  assert.deepEqual(name({ people: p(['painting', 'painting', 'painting'], [0]), doing: 'painting', idle: false, talk: true }), ['Ada speaking', 'With Bo and Cy']);
  assert.deepEqual(name({ people: p([null, null, null], [0, 2]), talk: true, place: 'Bar' }), ['Ada and Cy talking', 'With Bo · Bar']);
  assert.deepEqual(name({ people: p(['painting', 'reading']), doing: 'painting', idle: false, thing: 'Supper table' }), ['Supper table', 'Ada and Bo']);
});
test('two scenes of one name are told apart by the place, else by somebody in them', () => {
  const s = (place: string | null, ...n: string[]) => { const facts: SceneFacts = { people: who(...n), thing: 'Supper table', place }; return { name: 'Supper table', facts }; };
  assert.deepEqual(distinctNames([s('Library', 'Bo'), s('Kitchen', 'Kit')]), ['Supper table, Library', 'Supper table, Kitchen']);
  assert.deepEqual(distinctNames([s(null, 'Bo'), s(null, 'Kit')]), ['Supper table, Bo', 'Supper table, Kit']);
  assert.deepEqual(distinctNames([s('Library', 'Bo')]), ['Supper table']);
});
test('words of kinds and bodies; an id is never one', () => {
  assert.equal(sharedWords('eden:dance_together_activity@1220ab'), 'Dance'); assert.equal(sharedWords('eden:high_five_activity@12'), 'High five'); assert.equal(sharedWords('x:story_circle'), 'Story circle');
  assert.deepEqual(doingWords('sit'), { doing: 'sitting', idle: true }); assert.deepEqual(doingWords('paint'), { doing: 'painting', idle: false }); assert.equal(doingWords(undefined).doing, 'standing');
});

const box = (x: number, z: number, r: number) => [[x - r, z - r], [x + r, z - r], [x + r, z + r], [x - r, z + r]].map((p) => p.map((v) => v * 1000));
const read = (rows: Record<string, unknown>[], members: string[], at: Record<string, { p: number[]; activity?: string }>, more = {}) => {
  const nodes = new Map(rows.map((r) => [r.id as string, { parent: null, pos: [0, 0, 0], rot: [1073741824, 0, 0, 0], ...r }])) as unknown as Map<string, NodeRec>;
  return new SceneReader((n) => n).facts(members, { nodes, at: (id) => at[id], mine: () => false, talk: false, private: false, past: false, now: 1e6, ...more });
};
const WORLD = [{ id: 'g', kind: 'x:place', placeName: 'Garden', creatorNamed: true, outline: box(0, 0, 40) }, { id: 'l', kind: 'x:place', placeName: 'Lake pavilion', creatorNamed: true, outline: box(0, 0, 8) },
  { id: 'i', kind: 'x:place', placeName: 'zone-17-b', outline: box(0, 0, 2) }, { id: 'act', kind: 'x:dance_together_activity@12', fields: { 2: 2 } }, { id: 'bench', kind: 'x:bench@12' }];
const body = (id: string, name: string, more = {}) => ({ id, kind: 'souls:body', soul: id, name, ...more });
test('read from the stream: the smallest named place around them, an activity begun, and no machine\'s id', () => {
  const both = { a: { p: [1, 0, 1], activity: 'dance' }, b: { p: [2, 0, 1], activity: 'dance' } }, link = { links: [['souls:member', 'act']] };
  const f = read([...WORLD, body('a', 'Ada', link), body('b', 'Bo', link)], ['a', 'b'], both);
  assert.equal(sceneName(f).name, 'Dance at Lake pavilion');
  // (asked for, not begun: it is not going on yet)
  const asked = read([...WORLD.map((r) => r.id === 'act' ? { ...r, fields: { 2: 1 } } : r), body('a', 'Ada', link), body('b', 'Bo', link)], ['a', 'b'], both);
  assert.equal(asked.shared, undefined);
  // (a moment of the past: what is drawn and where, not the present's links)
  assert.equal(read([...WORLD, body('a', 'Ada', link), body('b', 'Bo', link)], ['a', 'b'], both, { past: true }).shared, undefined);
});
test('read from the stream: a bench walked to, then sat on', () => {
  const go = read([...WORLD, body('a', 'Ada', { links: [['souls:reserves', 'bench']] })], ['a'], { a: { p: [30, 0, 0], activity: 'walk' } });
  assert.deepEqual(name(go), ['Ada walking', 'Going to the bench']);
  // (#11327: one who pushes a swing takes no place of it, and is at it all the same)
  const push = (link: string) => name(read([...WORLD, body('a', 'Ada', { links: [[link, 'bench']] })], ['a'], { a: { p: [30, 0, 0], activity: 'push' } }));
  assert.deepEqual(push('souls:moves-at'), push('souls:reserves')); assert.match(push('souls:moves-at').join(), /the bench/);
  const sat = read([...WORLD, body('a', 'Ada', { parent: 'bench' })], ['a'], { a: { p: [30, 0, 0], activity: 'sit' } });
  assert.deepEqual(name(sat), ['Ada at the bench', 'Garden']);
});
test('read from the stream: near a place outside, never near a room; a region only where nothing smaller is near', () => {
  const ground = { id: 'ground', kind: 'x:a', parent: 'top' }, rows = [{ id: 'top', kind: 'x:t' }, ground, { id: 'house', kind: 'x:h', parent: 'ground' }, { id: 'floor', kind: 'x:f', parent: 'house' },
    { id: 'wash', kind: 'x:r', parent: 'floor', placeName: 'Washroom', creatorNamed: true, outline: box(0, 0, 2) }, { id: 'fire', kind: 'x:p', parent: 'ground', placeName: 'Campfire clearing', creatorNamed: true, outline: box(30, 0, 4) },
    { id: 'east', kind: 'x:p', parent: 'ground', placeName: 'East end', creatorNamed: true, outline: box(100, 0, 95) }, body('a', 'Ada')];
  const where = (x: number) => { const f = read(rows, ['a'], { a: { p: [x, 0, 0] } }); return f.place ? `${f.near ? 'near ' : ''}${f.place}` : null; };
  assert.equal(where(1), 'Washroom', 'in it'); assert.equal(where(-5), null, 'outside, near the room only: nothing is said');
  assert.equal(where(31), 'Campfire clearing'); assert.equal(where(40), 'near Campfire clearing', 'before the region it stands in'); assert.equal(where(120), 'East end');
});
test('read from the stream: of two rooms one above the other, the one whose floor and ceiling hold them', () => {
  const rows = [{ id: 'top', kind: 'x:t' }, { id: 'ground', kind: 'x:a', parent: 'top' }, { id: 'house', kind: 'x:h', parent: 'ground' }, { id: 'f0', kind: 'x:f', parent: 'house' }, { id: 'f1', kind: 'x:f', parent: 'house' },
    { id: 'living', kind: 'x:r', parent: 'f0', placeName: 'Living room', outline: box(0, 0, 4), fields: { 9: 2600 } }, { id: 'bed', kind: 'x:r', parent: 'f1', pos: [0, 2_900_000, 0], placeName: 'Bedroom', outline: box(0, 0, 2), fields: { 9: 2600 } }, body('a', 'Ada')];
  const where = (y: number, x = 1, z = 1, all: Record<string, unknown>[] = rows) => read(all, ['a'], { a: { p: [x, y, z] } }).place;
  assert.equal(where(.1), 'Living room', 'the smaller room is above them'); assert.equal(where(1.7), 'Living room'); assert.equal(where(2.9), 'Bedroom');
  // a long room in a house that stands turned by an eighth
  const turned = rows.map((r) => r.id === 'house' ? { ...r, rot: [992_008_094, 0, 410_903_207, 0] } : r.id === 'living' ? { ...r, outline: [[-9000, -1000], [9000, -1000], [9000, 1000], [-9000, 1000]] } : r);
  assert.equal(where(.1, 5, -5, turned), 'Living room'); assert.equal(where(.1, 5, 5, turned), undefined); assert.equal(where(.1, 7, 0, turned), undefined);
});
