// World housekeeping for the launcher (lane WORLDOPS): archive-first delete and restore, an audit log, and the few
// world-database reads/writes the launcher needs for ownership (god tokens, owner). Nothing here deletes world data:
// an archived world's folder is moved, whole, under <data>/archive/<id>/world and comes back with one command.
import { createHash } from 'node:crypto';
import { existsSync, mkdirSync, readFileSync, readdirSync, renameSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { DatabaseSync } from 'node:sqlite';
import { addLines } from '../lib/add-lines.mjs';
/** An old world's snapshot key file (apps/server/src/edge-snapshot.ts): removed on restore, so it boots with a new key. */
const SNAPSHOT_EPOCH_FILE = 'snapshot-epoch';

export const ARCHIVE_SCHEMA = 'world-archive/1';
const ID_RE = /^[a-z][a-z0-9-]{0,31}-\d{8}T\d{6}Z(-\d+)?$/, ID_STAMP = /-\d{8}T\d{6}Z(-\d+)?$/;
const writeJson = (file, v) => { const tmp = `${file}.${process.pid}.tmp`; writeFileSync(tmp, JSON.stringify(v, null, 2) + '\n'); renameSync(tmp, file); };
const stamp = (t) => new Date(t).toISOString().replace(/[-:]/g, '').replace(/\.\d+Z$/, 'Z');

/** Append-only record of who did what to which world (<data>/audit.jsonl). */
export function audit(dataDir, row) {
  addLines(join(dataDir, 'audit.jsonl'), JSON.stringify({ at: new Date().toISOString(), ...row }) + '\n');
}
export function readAudit(dataDir, slug) {
  let lines = []; try { lines = readFileSync(join(dataDir, 'audit.jsonl'), 'utf8').split('\n').filter(Boolean); } catch { return []; }
  return lines.map((l) => { try { return JSON.parse(l); } catch { return null; } }).filter((r) => r && (!slug || r.slug === slug));
}

// ---------- archive
const archiveRoot = (dataDir) => join(dataDir, 'archive');
/** An archive's record, or null when it can't be read or is not one. */
function archiveRecord(dataDir, id) {
  try {
    const a = JSON.parse(readFileSync(join(archiveRoot(dataDir), id, 'archived.json'), 'utf8'));
    return a?.schema === ARCHIVE_SCHEMA && typeof a.slug === 'string' ? a : null;
  } catch { return null; }
}
/** Every archived world, the oldest id first. One whose record can't be read is listed too, by what its id says of it,
 *  with `unreadable: true` (#9989): its data is kept, and so is its name. A folder with neither record nor data holds
 *  nothing (the archiving stopped before it began) and is passed over. */
export function listArchive(dataDir) {
  let ids = []; try { ids = readdirSync(archiveRoot(dataDir)).filter((d) => ID_RE.test(d)).sort(); } catch { return []; }
  return ids.flatMap((id) => {
    const at = join(archiveRoot(dataDir), id), a = archiveRecord(dataDir, id), hasData = existsSync(join(at, 'world'));
    if (!a && !hasData && !existsSync(join(at, 'archived.json'))) return [];
    if (a) return { id, slug: a.slug, name: a.entry?.name ?? a.slug, archivedAt: a.at, by: a.by, restoredAt: a.restoredAt ?? null, hasData };
    const slug = id.replace(ID_STAMP, '');
    return { id, slug, name: slug, archivedAt: null, by: null, restoredAt: null, hasData, unreadable: true };
  });
}
/** Slugs of archived (not restored) worlds: a new world never takes one, so a restore always has its address back. */
export const archivedSlugs = (dataDir) => new Set(listArchive(dataDir).filter((a) => !a.restoredAt).map((a) => a.slug));

/**
 * Stop a world, move its folder into the archive and drop it from the registry. Order matters for a crash halfway:
 * the record is written first, the registry entry goes next, the data moves last (a world left unregistered with
 * its data still in place is finished by restore; its slug stays reserved by the record).
 */
export function archiveWorld({ registry, dataDir }, slug, by, reason) {
  const w = registry.get(slug); if (!w) return null;
  const at = Date.now();
  let id = `${slug}-${stamp(at)}`;
  for (let i = 2; existsSync(join(archiveRoot(dataDir), id)); i++) id = `${slug}-${stamp(at)}-${i}`;
  const dest = join(archiveRoot(dataDir), id); mkdirSync(dest, { recursive: true });
  const { port: _p, ...entry } = w;
  writeJson(join(dest, 'archived.json'), { schema: ARCHIVE_SCHEMA, id, slug, entry, at: new Date(at).toISOString(), by, ...(reason ? { reason: String(reason).slice(0, 200) } : {}) });
  const src = registry.worldDir(slug);
  registry.remove(slug);
  if (existsSync(src)) renameSync(src, join(dest, 'world'));
  audit(dataDir, { op: 'archive', slug, id, by, ...(reason ? { reason: String(reason).slice(0, 200) } : {}) });
  return { id, slug, archive: dest };
}

/** Put an archived world back exactly where it was (same slug, same data, same owner); it wakes on first visit. */
export function restoreWorld({ registry, dataDir }, id, by) {
  if (!ID_RE.test(id ?? '')) return [400, { ok: false, code: 'invalid', message: 'id: an archive id from list-archive' }];
  const dest = join(archiveRoot(dataDir), id), recFile = join(dest, 'archived.json');
  if (!existsSync(dest)) return [404, { ok: false, code: 'not-found', message: `no archive ${id}` }];
  const rec = archiveRecord(dataDir, id);
  if (!rec) return [409, { ok: false, code: 'unreadable', message: `the record of ${id} (archived.json) can't be read, so it can't be restored by itself; nothing was changed, and what it holds is still there` }];
  if (rec.restoredAt) return [409, { ok: false, code: 'restored', message: `${id} was already restored at ${rec.restoredAt}` }];
  if (registry.slugs().has(rec.slug) || (rec.entry.aliases ?? []).some((s) => registry.slugs().has(s))) return [409, { ok: false, code: 'exists', message: `a world ${rec.slug} is registered; archive or rename it first` }];
  const data = join(dest, 'world'), target = registry.worldDir(rec.slug, rec.entry);
  if (existsSync(data)) {
    if (existsSync(target)) return [409, { ok: false, code: 'occupied', message: `${target} exists; move it aside first` }];
    mkdirSync(join(registry.dataDir, 'worlds'), { recursive: true });
    renameSync(data, target);
  } else if (!existsSync(target)) return [409, { ok: false, code: 'no-data', message: `${id} holds no world data` }];
  rmSync(join(target, SNAPSHOT_EPOCH_FILE), { force: true });   // E6: a new snapshot key at its next boot (edge-snapshot.ts)
  registry.add({ ...rec.entry, slug: rec.slug, port: null });
  writeJson(recFile, { ...rec, restoredAt: new Date().toISOString(), restoredBy: by });
  audit(dataDir, { op: 'restore', slug: rec.slug, id, by });
  return [200, { ok: true, slug: rec.slug, id }];
}

// ---------- the world's own database (owner, god tokens); the launcher opens it only while the world is stopped,
// except for read-only lookups and single-row token inserts (WAL + busy timeout, as the server itself allows)
const open = (file, readOnly = false) => { const db = new DatabaseSync(file, { readOnly }); if (!readOnly) db.exec('PRAGMA busy_timeout = 5000'); return db; };
export const hashToken = (t) => createHash('sha256').update(t).digest('hex');
/** The label of a god token of this world, '' for an unlabelled one, or null if it is not one. */
export function tokenLabel(file, worldId, token) {
  if (!existsSync(file) || !/^god_\S+$/.test(token ?? '')) return null;
  const db = open(file, true);
  try { const r = db.prepare('SELECT label FROM god_tokens_v1 WHERE world_id=? AND token_hash=?').get(worldId, hashToken(token)); return r ? (r.label ?? '') : null; }
  catch { return null; } finally { db.close(); }
}
export function addGodToken(file, worldId, token, label) {
  const db = open(file);
  try { db.prepare('INSERT INTO god_tokens_v1 (world_id, token_hash, label, created_at) VALUES (?, ?, ?, ?)').run(worldId, hashToken(token), label.slice(0, 60), Date.now()); }
  finally { db.close(); }
}
/** Remove god tokens (all, or those whose label starts with `prefix`); returns how many. */
export function dropGodTokens(file, worldId, prefix) {
  const db = open(file);
  try {
    const r = prefix === undefined
      ? db.prepare('DELETE FROM god_tokens_v1 WHERE world_id=?').run(worldId)
      : db.prepare('DELETE FROM god_tokens_v1 WHERE world_id=? AND substr(label, 1, ?)=?').run(worldId, prefix.length, prefix);
    return Number(r.changes);
  } finally { db.close(); }
}
/** Rewrite the owner in the world's meta row (the world must be stopped). */
export function setWorldOwner(file, worldId, owner) {
  const db = open(file);
  try {
    const r = db.prepare('SELECT body FROM world_meta_v1 WHERE world_id=?').get(worldId);
    if (!r) throw new Error(`no world_meta_v1 row for ${worldId}`);
    db.prepare('UPDATE world_meta_v1 SET body=? WHERE world_id=?').run(JSON.stringify({ ...JSON.parse(r.body), owner }), worldId);
  } finally { db.close(); }
}

/** Product worlds: never test worlds, whatever a flag or list says. */
export const NEVER_TEST_SLUGS = ['eden-2026', 'mars-college-2026', 'mars-college-2027', 'mars-2027', 'godmode-lab', 'my-mars-college-2026-3', 'little-martians-arium', 'eden', 'mars', 'littlemartians'];
/** op set-test: flag (or unflag) a scratch world as a test world: the usage report leaves its accounts out (usage.mjs). */
export function opSetTest({ body, registry, dataDir, log = () => {} }) {
  const w = registry.get(typeof body?.slug === 'string' ? body.slug : '');
  if (!w) return [404, { ok: false, code: 'not-found', message: 'no world by that slug' }];
  if (typeof body?.test !== 'boolean') return [400, { ok: false, code: 'invalid', message: 'test: true or false' }];
  if (body.test && (w.fork || NEVER_TEST_SLUGS.includes(w.slug) || NEVER_TEST_SLUGS.includes(w.worldKey))) return [403, { ok: false, code: 'op.not-test-world', message: `${w.slug} is a product world, never a test world` }];
  registry.update(w.slug, { test: body.test });
  audit(dataDir, { op: 'set-test', slug: w.slug, by: 'operator', test: body.test });
  log(`${w.slug} is ${body.test ? 'a test world' : 'no longer a test world'} (operator)`);
  return [200, { ok: true, slug: w.slug, test: body.test }];
}
