// The order of a kind's slots (#9497): worlds have a slot by its number, so an entry never gives one another.
import test from 'node:test';
import assert from 'node:assert/strict';
import {copyFileSync, mkdirSync, mkdtempSync, readFileSync, rmSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {dirname, join} from 'node:path';
import {fileURLToPath, pathToFileURL} from 'node:url';
import * as C from './check.mjs';
import {ACTIVITIES_DIR, expand} from './activity.mjs';
import * as F from './format.mjs';
import * as S from './slot-order.mjs';

const entries = F.loadDir(C.KINDS_DIR).map(f => F.parseEntry(readFileSync(f, 'utf8')).entry);
const band = () => structuredClone(entries.find(e => e.kind === 'eden:band'));
const found = (now, was = ['a', 'b', 'c']) => S.orderFindings('fixture:kind', now, was).map(f => [f.field, f.reason.replace(/, so every world .*/, ''), f.fix.replace(/(; in an entry with a "from" line.*?)?\. Only if no release has .*/, '')]);
/** The band with its slots in another order: `make` gets them as [name, slot] pairs. */
const reslotted = make => { const e = band(); e.slots = Object.fromEntries(make(Object.entries(e.slots))); return C.checkText(JSON.stringify(e)); };

test('a new slot written before a listed one is refused by name, and the fix says to add it at the end', () => {
  assert.deepEqual(found(['new', 'a', 'b', 'c']), [['new', 'new slot "new" is written before "a", which worlds have as number 1 and would now be number 2', 'write "new" after "c", at the end of the slots']]);
  assert.deepEqual(found(['a', 'b', 'x', 'y', 'c']).map(f => f[0]), ['x', 'y'], 'each new one by name');
  // the first case, as #9258 wrote it, held to what 0.196 shipped
  const [was] = S.LIST.renumbered;
  assert.deepEqual(S.orderFindings('eden:band', Object.keys(band().slots), was.was).map(f => f.field), ['in_front', 'beside']);
  // through the gate, in a real entry
  const {findings} = reslotted(s => [['drummer', s[1][1]], ...s]);
  assert.deepEqual(findings.map(f => [f.rule, f.path]), [['slot-order', 'slots.drummer']]);
  assert.match(findings[0].fix, /"drummer" after "at_the_stand", at the end/);
});

test('a new slot at the end passes, listed or not yet', () => {
  assert.deepEqual(found(['a', 'b', 'c', 'd', 'e']), []);
  assert.deepEqual(found(['a', 'b', 'c']), []);
  assert.deepEqual(found(['a'], []), [], 'the first slot of a kind that had none');
  assert.deepEqual(reslotted(s => [...s, ['drummer', s[1][1]]]).findings, []);
});

test('a removed, a renamed and a moved slot are each named for what they are', () => {
  assert.deepEqual(found(['a', 'c']), [['b', 'slot "b" (number 2) is removed: a world may have a thing or a body in it', 'put "b" back as number 2']]);
  assert.deepEqual(found(['a', 'b']).map(f => f[1]), ['slot "c" (number 3) is removed: a world may have a thing or a body in it']);
  assert.deepEqual(found([]).length, 3);
  assert.deepEqual(found(['a', 'x', 'c']), [['b', 'slot "b" (number 2) is renamed "x": a world has things and bodies in "b"', 'keep the name "b"; what people read is the entry\'s text']]);
  assert.deepEqual(found(['b', 'a', 'c']), [['a', 'slots "a", "b" changed places among themselves, and worlds have them by number', 'keep the listed order: "a", "b", "c"']]);
  // two faults at once keep their own names
  assert.deepEqual(found(['x', 'y', 'b', 'c']).map(f => [f[0], /renamed|new slot/.exec(f[1])[0]]), [['a', 'renamed'], ['y', 'new slot']]);
});

test('today\'s entries keep the order, and every slot of each is listed', () => {
  assert.deepEqual(entries.flatMap(e => S.orderFindings(e.kind, Object.keys(e.slots ?? {}))), []);
  // A place that is not listed is one the next change could write another before, unseen.
  const {list} = S.listed(entries);
  assert.equal(readFileSync(new URL('./cases/slot-order.json', import.meta.url), 'utf8'), S.text(list), 'run node tools/entry/slot-order.mjs, and commit cases/slot-order.json with the entry');
});

test('the list learns a slot at the end and never takes an order the gate refuses', () => {
  const list = {...S.LIST, slots: {'fixture:kind': ['a', 'b']}}, kind = (...names) => [{kind: 'fixture:kind', slots: Object.fromEntries(names.map(n => [n, {}]))}];
  assert.deepEqual(S.listed(kind('a', 'b', 'c'), list).list.slots, {'fixture:kind': ['a', 'b', 'c']});
  const refused = S.listed(kind('c', 'a', 'b'), list);
  assert.deepEqual([refused.findings.map(f => [f.kind, f.field]), refused.list.slots], [[['fixture:kind', 'c']], list.slots]);
  assert.deepEqual(S.listed([], list).list.slots, list.slots, 'a kind that is gone keeps its line');
});

test('each refusal says what to do in an entry written from a short file, and for a slot no release has', () => {
  const of = now => S.orderFindings('fixture:kind', now, ['a', 'b', 'c'])[0].fix;
  assert.match(of(['a', 'new', 'b', 'c']), /at the end of the slots; in an entry with a "from" line, run tools\/entry\/activity\.mjs on that short file again/);
  // the slot to look for in the release is the first one that would move, not the new one
  for (const [now, slot] of [[['a', 'new', 'b', 'c'], 'b'], [['a', 'c'], 'b'], [['a', 'x', 'c'], 'b'], [['b', 'a', 'c'], 'a']]) assert.match(of(now), new RegExp(`Only if no release has "${slot}" \\(this file at the newest v\\* tag does not name it\\): correct the kind's line in tools/entry/cases/slot-order\\.json by hand .* only its reviewer checks`));
});

test('an entry written from a short file keeps the listed order: a role\'s new place goes last, and the gate passes it', () => {
  const short = n => JSON.parse(readFileSync(`${ACTIVITIES_DIR}/${n}.json`, 'utf8')), names = s => Object.keys(expand(s).slots);
  const checked = s => C.checkText(JSON.stringify(expand(s))).findings.filter(f => f.rule === 'slot-order').map(f => [f.field, /renamed|removed/.exec(f.reason)?.[0]]);
  // side A's fourth place: side A's are written before side B's, which worlds have as 4 to 6
  const s = short('petanque_piste'), was = names(s), a = s.roles.side_a.places.slots;
  a.side_a_4 = {...a.side_a_3, at_mm: [a.side_a_3.at_mm[0] + 700, ...a.side_a_3.at_mm.slice(1)]};
  delete a.side_a_4.stand;
  assert.deepEqual(names(s), [...was, 'side_a_4']);
  assert.deepEqual(expand(s).forms.join_side_a.takes.place.of, ['side_a_1', 'side_a_2', 'side_a_3', 'side_a_4'], 'it is side A\'s all the same');
  assert.deepEqual(checked(s), []);
  // the band's own case: a third place for its players
  const b = short('band'); b.roles.player.join.slots.behind = {at_mm: [-900, 0, 0], yaw_mdeg: 0};
  assert.deepEqual([names(b), checked(b)], [['in_front', 'beside', 'at_the_stand', 'behind'], []]);
  // a renamed place stays where it is, so it is named as renamed; a kind worlds do not have is written as before
  const r = short('petanque_piste'), of = r.roles.side_a.places.slots;
  r.roles.side_a.places.slots = {side_a_1: of.side_a_1, middle: of.side_a_2, side_a_3: of.side_a_3};
  assert.deepEqual(checked(r), [['side_a_2', 'renamed']]);
  assert.deepEqual(names({...b, kind: 'fixture:band'}), ['in_front', 'beside', 'behind', 'at_the_stand']);
});

test('the writer still loads where it is carried without the list (the Soul client), and then writes roles in order', async () => {
  const at = mkdtempSync(join(tmpdir(), 'carried-'));
  try {
    for (const f of ['tools/entry/activity.mjs', 'tools/entry/format.mjs', 'tools/entry/own-moves.mjs', 'content/own-moves.json', 'content/reactions.json', 'tools/lib/is-main.mjs', 'packages/form-rules/placements.json']) { mkdirSync(dirname(join(at, f)), {recursive: true}); copyFileSync(new URL(`../../${f}`, import.meta.url), join(at, f)); }
    const carried = await import(pathToFileURL(join(at, 'tools/entry/activity.mjs')).href);
    const b = JSON.parse(readFileSync(`${ACTIVITIES_DIR}/band.json`, 'utf8'));
    assert.deepEqual(carried.expand(b), expand(b));
  } finally { rmSync(at, {recursive: true, force: true}); }
});

test('the band is the one kind renumbered with every slot kept, said by name whenever it is checked', () => {
  assert.deepEqual(S.LIST.renumbered, [{kind: 'eden:band', release: '0.197', was: ['at_the_stand'], issue: 9497}], 'add none: a new slot goes at the end');
  const {findings, warnings} = C.checkText(JSON.stringify(band()));
  assert.deepEqual([findings, warnings.map(w => [w.rule, w.path])], [[], [['slot-renumbered', 'slots.at_the_stand']]]);
  assert.match(warnings[0].reason, /^0\.197 moved "at_the_stand" from number 1 to 3: .*\(#9497\)$/);
  // worlds made by 0.197 have the new order, so going back is refused too
  assert.ok(reslotted(s => [s[2], s[0], s[1]]).findings.some(f => f.rule === 'slot-order'));
});
