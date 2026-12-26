// The list of kinds a release knows and no library offers (v2/tools/import-eden/export/known-kinds.ts, #11113), against every
// template: one that brings a kind the list lacks is named. Beside the templates' other check, whose job runs on a change to them.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { KINDS, drawnByName, knownKinds, listed } from '../../v2/tools/import-eden/export/known-kinds.ts';
import { entriesIn } from '../../v2/tools/import-eden/export/with.ts';
import { factsOf, templates } from './clear.mjs';

const dir = fileURLToPath(new URL('../../worlds/templates/', import.meta.url));

test('the list names each kind once, by name, and none that has an entry', () => {
  const names = listed().map(([name]) => name), entries = entriesIn(KINDS);
  assert.ok(names.length > 300);
  assert.deepEqual(names, [...new Set(names)].sort());
  assert.deepEqual(names.filter((n) => entries.has(n)), [], 'a kind that is in the library now goes from the list: run known-kinds.ts');
  const drawn = drawnByName();
  assert.deepEqual(listed().filter(([name, , , by]) => by === 'page' && !drawn(name)).map(([name]) => name), [], 'the page draws those it is said to');
});

const names = new Set(listed().map(([name]) => name)), has = new Set(entriesIn(KINDS).keys()), drawn = drawnByName();
const lacks = (facts) => knownKinds([facts], has, drawn).map(([name]) => name).filter((name) => !names.has(name));
test('every kind of a template that keeps its facts is in the library or on the list', () => {
  const files = readdirSync(dir).map((d) => `${dir}${d}/facts.json`).filter((f) => existsSync(f));
  assert.ok(files.length >= 2);
  for (const f of files) assert.deepEqual(lacks(JSON.parse(readFileSync(f, 'utf8'))), [], `run known-kinds.ts on ${f.slice(dir.length)}`);
});
for (const template of templates()) test(`${template}: every kind is in the library or on the list`, () => {
  assert.deepEqual(lacks(factsOf(template)), [], `run known-kinds.ts on the facts of ${template}`);
});

test('a row stays as it is, but for more slots or a look the page has since', () => {
  const kept = [['eden:a', '1', 1, 'file', '1=ab'], ['eden:gone', '9', 0, 'page', '1']], look = (ref) => ({ ref, body: JSON.stringify({ hash: `h${ref[2]}` }) });
  const facts = { kinds: [{ ref: 'core-a@2', hash: '2', name: 'core:a', slots: 2 }, { ref: 'b@1', hash: '3', name: 'eden:eden_b', slots: 0 }, { ref: 'b@2', hash: '4', name: 'eden:eden_b', slots: 0 }, { ref: 'c@1', hash: '5', name: 'core:c', slots: 0 }], things: [{ ref: 'b@1', slots: [{ n: 3 }] }], ground: { defs: [look('b@1'), look('b@2')] } };
  assert.deepEqual(knownKinds([facts], new Set(['eden:c']), (k) => k === 'eden:a', kept), [['eden:a', '1', 2, 'page', '1=ab,2'], ['eden:b', '4', 3, 'file', '1=h1,2=h2'], ['eden:gone', '9', 0, 'page', '1']]);
  assert.throws(() => knownKinds([{ kinds: [{ ref: 'd@1', hash: '6', name: 'core:d', slots: 0 }], things: [] }], new Set(), () => false), /eden:d: neither/);
  assert.throws(() => knownKinds([{ kinds: [{ ref: 'other@1', hash: '6', name: 'core:d', slots: 0 }], things: [] }], new Set(), () => true), /is not its name/);
});
