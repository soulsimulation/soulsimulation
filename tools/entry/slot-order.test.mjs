// The order of a kind's slots (#9497): worlds have a slot by its number, so an entry never gives one another.
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {fileURLToPath} from 'node:url';
import * as C from './check.mjs';
import * as F from './format.mjs';
import * as S from './slot-order.mjs';

const entries = F.loadDir(C.KINDS_DIR).map(f => F.parseEntry(readFileSync(f, 'utf8')).entry);
const band = () => structuredClone(entries.find(e => e.kind === 'eden:band'));
const found = (now, was = ['a', 'b', 'c']) => S.orderFindings('fixture:kind', now, was).map(f => [f.field, f.reason.replace(/, so every world .*/, ''), f.fix]);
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

test('the band is the one known exception, said by name whenever it is checked', () => {
  assert.deepEqual(S.LIST.renumbered, [{kind: 'eden:band', release: '0.197', was: ['at_the_stand'], issue: 9497}], 'add none: a new slot goes at the end');
  const {findings, warnings} = C.checkText(JSON.stringify(band()));
  assert.deepEqual([findings, warnings.map(w => [w.rule, w.path])], [[], [['slot-renumbered', 'slots.at_the_stand']]]);
  assert.match(warnings[0].reason, /^0\.197 moved "at_the_stand" from number 1 to 3: .*\(#9497\)$/);
  // worlds made by 0.197 have the new order, so going back is refused too
  assert.ok(reslotted(s => [s[2], s[0], s[1]]).findings.some(f => f.rule === 'slot-order'));
});
