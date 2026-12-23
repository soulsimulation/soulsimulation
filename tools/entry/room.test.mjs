// #9535: what a shipped case puts in a place, the world lets in. A form's put is refused by the world when the thing has no
// room in a place that states its room (`fits_mm`) and names no kinds; the rules the cases run on do not ask it. So each
// thing a case puts in such a place, or makes there, stands in it here (`stands`), over every case and kind that ships.
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync, readdirSync} from 'node:fs';
import {fileURLToPath} from 'node:url';
import {join} from 'node:path';
import {stands} from './check.mjs';

const root = fileURLToPath(new URL('../../', import.meta.url));
const json = (dir) => readdirSync(join(root, dir), {recursive: true}).filter((f) => f.endsWith('.json')).sort()
  .map((f) => [f, JSON.parse(readFileSync(join(root, dir, f), 'utf8'))]);
const plain = (kind) => String(kind ?? '').split('@')[0];

/** The puts of `files` that have no room, each in words, and how many were asked. */
function noRoom(files, kinds) {
  const out = [];
  let asked = 0;
  for (const [file, doc] of files) for (const c of Array.isArray(doc.cases) ? doc.cases : []) {
    const is = new Map(Object.entries(c.state?.nodes ?? {}).map(([id, n]) => [id, plain(n?.kind)]));
    for (const step of c.do ?? []) for (const change of Array.isArray(step.expect?.changes) ? step.expect.changes : []) {
      if (change.change === 'create') is.set(change.node, plain(change.kind));
      const at = change.to;
      const place = kinds.get(is.get(at?.node))?.slots?.[at?.slot];
      const size = kinds.get(is.get(change.node))?.geometry?.bounds_mm;
      if (place?.admits !== 'thing' || !place.fits_mm || place.kinds?.length || !size) continue;
      asked++;
      if (!stands(size, place.fits_mm)) out.push(`${file}: ${c.name}: ${is.get(change.node)} (${size.join(' x ')} mm) into "${at.slot}" of ${is.get(at.node)} (room for ${place.fits_mm.join(' x ')} mm)`);
    }
  }
  return {out, asked};
}

const kinds = new Map([...json('packages/form-rules/cases/kinds'), ...json('content/kinds')].map(([, k]) => [k.kind, k]));

test('every thing a shipped case puts in a place has room there', () => {
  const {out, asked} = noRoom(json('packages/form-rules/cases'), kinds);
  assert.deepEqual(out, [], 'the place states too little room, or the case wants a smaller thing');
  assert.ok(asked >= 16, `${asked} puts asked`);
});

test('a case that puts a thing in too small a place is named', () => {
  const low = new Map([['t:box', {slots: {in: {admits: 'thing', fits_mm: [100, 50, 100]}}}], ['t:jug', {geometry: {bounds_mm: [90, 60, 90]}}]]);
  const change = (c) => [['f', {cases: [{name: 'n', state: {nodes: {b: {kind: 't:box'}, j: {kind: 't:jug'}}}, do: [{expect: {changes: [c]}}]}]}]];
  const said = ['f: n: t:jug (90 x 60 x 90 mm) into "in" of t:box (room for 100 x 50 x 100 mm)'];
  assert.deepEqual(noRoom(change({change: 'reparent', node: 'j', to: {node: 'b', slot: 'in'}}), low).out, said);
  assert.deepEqual(noRoom(change({change: 'create', node: 'j2', kind: 't:jug', to: {node: 'b', slot: 'in'}}), low).out, said);
});
