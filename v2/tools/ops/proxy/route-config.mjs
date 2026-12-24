// Placement/cutover writers share this per-file lock and atomic read-modify-publish operation.
// The origin only reads the resulting file; no public route calls this writer.
// The lock is `<file>.lock` (tools/world-launcher/world-machines.mjs `tryLock`, which says whose it is and when it is taken
// over), the same one the switch of an old world's page takes (tools/world-launcher/v2-switch.mjs). A writer waits 5 s
// for a living owner, then refuses `world-route-update-busy`; a lock that grows old is named by the watcher (../watch/look.mjs).
import { existsSync } from 'node:fs';
import { access, mkdir, open, readFile, rename, rm } from 'node:fs/promises';
import { dirname } from 'node:path';
import { readWorldRoutes } from '../../origin/world-routes.mjs';

// The lock is this folder's own copy (install.sh `ops`), never the installed origin's: a move back to an older release
// lays that release's origin first, and its ops only with its placement, which may wait (v2/docs/release.md). An origin
// up to 0.197 knows no lock, and nothing here would load beside it.
const { tryLock, unlock } = await import(existsSync(new URL('./world-machines.mjs', import.meta.url))
  ? './world-machines.mjs' : '../../../../tools/world-launcher/world-machines.mjs');

/** Takes `lock`, waiting until `until` for a living owner; resolves the words it holds. */
async function take(lock, until) {
  for (;;) {
    const mine = tryLock(lock);
    if (mine) return mine;
    if (Date.now() >= until) throw Error('world-route-update-busy');
    await new Promise(resolve => setTimeout(resolve, 25));
  }
}

/** `text` in `file` by rename, its bytes on the disk first; `ready(next)` runs before the rename and may refuse it. */
async function put(file, text, ready = async () => {}) {
  const next = `${file}.next`;
  await rm(next, { force: true });   // a killed writer's
  try {
    const handle = await open(next, 'wx', 0o644);
    try { await handle.writeFile(text); await handle.sync(); } finally { await handle.close(); }
    await ready(next);
    await rename(next, file);
  } finally { await rm(next, { force: true }); }
}

/** Patch one world without losing other worlds or a concurrent writer's fields. A living writer's lock is waited for,
 *  never taken. The table as it was before the change stays beside it, `<file>.before`. With no table one is begun, unless
 *  it was lost: a `.before` is there, or the caller knows of other worlds (`begin: false`): `world-routes-missing`. */
export async function updateWorldRoute(file, world, patch, { expected, machines, begin = true } = {}) {
  if (!/^[a-z0-9][a-z0-9-]{0,62}$/.test(world) || !patch || Object.keys(patch).some(k => !['gateway', 'stream', 'history', 'canonical', 'archived', 'machine'].includes(k))) throw Error('world-route-update-invalid');
  await mkdir(dirname(file), { recursive: true });
  const lock = `${file}.lock`, mine = await take(lock, Date.now() + 5000);
  try {
    let value, before = null;
    try { before = await readFile(file, 'utf8'); value = JSON.parse(before); } catch (error) {
      if (error.code !== 'ENOENT') throw error;
      if (!begin || await access(`${file}.before`).then(() => true, () => false)) throw Error('world-routes-missing');
      value = { schema: 'souls/world-routes/1', worlds: {} };
    }
    if (value?.schema !== 'souls/world-routes/1' || !value.worlds || Array.isArray(value.worlds)) throw Error('world-routing-unconfigured');
    if (expected) {
      const current = readWorldRoutes(file)[world];
      if (!current || ['gateway','stream','history','canonical','archived'].some(key => current[key] !== expected[key])) throw Error('world-route-occupied');
    }
    value.worlds[world] = { ...value.worlds[world], ...patch };
    const text = `${JSON.stringify(value, null, 2)}\n`;
    await put(file, text, async next => {
      readWorldRoutes(next, machines);
      if (before !== null) await put(`${file}.before`, before);   // only a table that a good one follows
    });
    const parent = await open(dirname(file), 'r');
    try { await parent.sync(); } finally { await parent.close(); }
  } finally { unlock(lock, mine); }
}
