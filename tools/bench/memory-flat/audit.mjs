// Preloaded (--import) into a Soul client's process: after each sync and each applied entry (at most one a second), what
// the client reads from its copy beside what another checkout of the client reads from the same copy: places, clock,
// calendar, calendar items, the rules' state, shapes, rows' facts, and which rows changed since the last reading.
// AUDIT_PKG, AUDIT_NEW (this client's src), AUDIT_OLD (the other's src), AUDIT_HOME, AUDIT_OUT (one JSON line a reading).
import { appendFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { isMainThread } from 'node:worker_threads';
const { AUDIT_PKG, AUDIT_NEW, AUDIT_OLD, AUDIT_HOME, AUDIT_OUT } = process.env;
if (isMainThread && AUDIT_OUT) {
  const wire = await import(pathToFileURL(join(AUDIT_PKG, 'replica.js')).href);
  const from = async (src) => { const [c, k, w, s] = await Promise.all(['brief/copy.mjs', 'clock/clock.mjs', 'schedule/world.mjs', 'check/state.mjs'].map((f) => import(pathToFileURL(join(src, f)).href))); return { ...c, ...k, ...w, ...s }; };
  const now = await from(AUDIT_NEW), old = await from(AUDIT_OLD);
  const plain = (v) => (v instanceof Uint8Array ? Buffer.from(v).toString('hex') : v instanceof Map ? [...v].map(([k, x]) => [String(k), plain(x)]) : v instanceof Set ? [...v].map(plain) : Array.isArray(v) ? v.map(plain) : typeof v === 'bigint' ? `${v}n` : v && typeof v === 'object' ? Object.entries(v).map(([k, x]) => [k, plain(x)]) : v ?? null);
  const text = (v) => JSON.stringify(plain(v));
  const FACTS = ['id', 'kind', 'entry', 'parent', 'children', 'pos', 'rot', 'level', 'scale', 'soul', 'members', 'started', 'outline', 'within', 'surfaces', 'slot', 'slots', 'solids', 'seated', 'claimed', 'waits', 'goal', 'load', 'braced', 'links', 'linked', 'course', 'origin', 'fields'];
  let was = null, last = 0, n = 0, asked = false;
  const read = (copy) => {
    asked = false; if (copy.empty()) return; last = Date.now();
    const kinds = now.kindsIn(join(AUDIT_HOME, 'kinds'), 'souls:body'), differs = [];
    const same = (what, f) => { const a = text(f(now)), b = text(f(old)); if (a !== b) { let k = 0; while (a[k] === b[k]) k++; differs.push({ what, now: a.slice(Math.max(0, k - 60), k + 80), old: b.slice(Math.max(0, k - 60), k + 80) }); } };
    same('places', (m) => m.posesOf(copy)); same('clock', (m) => m.clockOf(copy)); same('calendar', (m) => m.calendarOf(copy));
    same('calendar items', (m) => m.calendarItems(copy, kinds).map(({ words, ...i }) => i));
    same('state', (m) => m.stateOf(copy, kinds, 'me')); same('shapes', (m) => m.shapesOf(copy));
    same('rows', (m) => [...m.rowsOf(copy).values()].map((r) => FACTS.map((k) => r[k])));
    const rows = { now: now.rowsOf(copy), old: old.rowsOf(copy) }; let added = 0, removed = 0, changed = 0;
    if (was) {
      const moved = (a, b) => { const out = []; for (const [id, r] of b) if (a.get(id)?.own !== r.own) out.push(id); return out.join(' '); };
      const x = moved(was.now, rows.now), y = moved(was.old, rows.old); changed = y ? y.split(' ').length : 0; if (x !== y) differs.push({ what: 'which changed', now: x.slice(0, 200), old: y.slice(0, 200) });
      for (const id of rows.old.keys()) if (!was.old.has(id)) added++; for (const id of was.old.keys()) if (!rows.old.has(id)) removed++;
    }
    was = rows;
    appendFileSync(AUDIT_OUT, `${JSON.stringify({ at: Date.now(), n: ++n, rows: rows.old.size, added, removed, changed, differs })}\n`);
  };
  const finish = wire.Copy.prototype.finish;
  wire.Copy.prototype.finish = function (...x) {
    const out = finish.apply(this, x);
    if (!asked) { asked = true; setTimeout(() => { try { read(this); } catch (e) { appendFileSync(AUDIT_OUT, `${JSON.stringify({ at: Date.now(), failed: String(e.stack).slice(0, 400) })}\n`); } }, Math.max(0, last + 1000 - Date.now())); }
    return out;
  };
}
