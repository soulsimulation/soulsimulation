// Tests only: a creator's folder whose client is a stand-in, for probe-edits.test.mjs and release-probe.test.mjs (#9551).
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

/** A folder with a stand-in client. `faults`: each a JavaScript condition on (verb, n: the calls of that verb so far). */
export function folder({ refuse = 'false', crash = 'false', lose = 'false', answerLost = 'false' } = {}) {
  const dir = mkdtempSync(join(tmpdir(), 'probe-edits-')); mkdirSync(join(dir, '.souls'));
  writeFileSync(join(dir, 'eden.mjs'), `import { existsSync, readFileSync, writeFileSync } from 'node:fs';
const W = ${JSON.stringify(join(dir, 'world.json'))}, w = existsSync(W) ? JSON.parse(readFileSync(W, 'utf8')) : { things: [], calls: {}, next: 1, words: [] };
const [, , god, verb, ...a] = process.argv, n = w.calls[verb] = (w.calls[verb] ?? 0) + 1;
const end = (o, code = 0) => { writeFileSync(W, JSON.stringify(w)); if (o) console.log(JSON.stringify(o)); process.exit(code); };
w.words.push([god, verb]);
if (verb === 'place' && (${crash})) { console.error('TypeError: boom\\n    at x (y.mjs:1:1)'); end(null, 1); }
if (verb !== 'quit' && (${refuse})) end({ ok: false, code: 'edit.refused-here', detail: 'no' }, 1);
if (verb === 'describe') end({ ok: true, nodes: [{ id: 'aa-1', kind: 'souls:world@1', parent: null }, { id: 'aa-2', kind: 'souls:ground@1', parent: 'aa-1' }] });
if (verb === 'place') {
  const id = 'bb-' + w.next++, name = a[a.indexOf('--title') + 1];
  const at = a[a.indexOf('--at') + 1];
  if (a[a.indexOf('--in') + 1] !== 'aa-2') end({ ok: false, code: 'relation-unknown' }, 1);
  if (w.things.some((t) => t.at === at)) end({ ok: false, code: 'edit.overlaps-thing' }, 1);
  if (!(${lose})) w.things.push({ id, name, at });
  if (${answerLost}) end({ ok: false, code: 'timeout' }, 1);
  end({ ok: true, names: { 1: id } });
}
if (verb === 'export') { writeFileSync(a[0], JSON.stringify({ format: 'souls-world/1', nodes: [{ id: 'aa-2', kind: 'souls:ground@1', fields: {} }, ...w.things.map((t) => ({ id: t.id, kind: a.kind, fields: { 4: { map: [[21, { id: 'w' + t.id }]] } } }))], words: Object.fromEntries(w.things.map((t) => ['w' + t.id, t.name])) })); end({ ok: true, file: a[0] }); }
if (verb === 'batch') { const gone = JSON.parse(a[0]).map((o) => o.node); w.things = w.things.filter((t) => !gone.includes(t.id)); end({ ok: true }); }
end({ ok: true });
`);
  return { dir, world: () => JSON.parse(readFileSync(join(dir, 'world.json'), 'utf8')), done: () => rmSync(dir, { recursive: true, force: true }) };
}
