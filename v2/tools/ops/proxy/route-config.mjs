// Placement/cutover writers share this per-file lock and atomic read-modify-publish operation.
// The origin only reads the resulting file; no public route calls this writer.
//
// The lock is a symbolic link `<file>.lock` whose target is not a path but its owner's words (pid, when that process
// started, the boot, the pid namespace, the machine), so it is taken and signed in one step and any reader can say whose
// it is. A writer killed in between leaves it; the next one takes it over only when that owner is surely gone:
// - the machine has started again since (another boot id of the same machine), or
// - in the same boot and the same pid namespace, no process has that pid, or the one that has it started at another time.
// Whatever cannot be told (another namespace or machine, a folder an older writer left, words that do not read) is
// taken for a living writer: refused `world-route-update-busy` after 5 s, and named by the watcher (../watch/look.mjs).
// A take-over is itself held by such a lock, named after the dead owner, so of several that find it only one removes it.
import { createHash, randomUUID } from 'node:crypto';
import { readFileSync, readlinkSync } from 'node:fs';
import { hostname } from 'node:os';
import { access, mkdir, open, readFile, readlink, rename, rm, symlink, unlink } from 'node:fs/promises';
import { dirname } from 'node:path';
import { readWorldRoutes } from '../../origin/world-routes.mjs';

const said = (read) => { try { return read().trim() || null; } catch { return null; } };
const linux = process.platform === 'linux';
/** When process `pid` started, in the kernel's ticks since the boot (`/proc/<pid>/stat`, field 22), or null. */
const startOf = (pid) => said(() => { const s = readFileSync(`/proc/${pid}/stat`, 'utf8'); return s.slice(s.lastIndexOf(')') + 2).split(' ')[19]; });
/** This process as a lock names it. Off Linux (a laptop's tests) there is no boot id, so only the pid tells. */
const self = () => ({ pid: process.pid, start: startOf(process.pid), boot: linux ? said(() => readFileSync('/proc/sys/kernel/random/boot_id', 'utf8')) : 'none',
  ns: linux ? said(() => readlinkSync('/proc/self/ns/pid')) : 'none',
  machine: createHash('sha256').update(`souls-routes ${linux ? said(() => readFileSync('/etc/machine-id', 'utf8')) ?? randomUUID() : hostname()}`).digest('hex').slice(0, 16) });

/** Whether the owner a lock's words name is surely gone, asked from `me`; false whenever it cannot be told. */
export function gone(words, me = self(), { alive = (pid) => { try { process.kill(pid, 0); return true; } catch (e) { return e.code !== 'ESRCH'; } }, started = startOf } = {}) {
  let o; try { o = JSON.parse(words); } catch { return false; }
  if (!o || !Number.isSafeInteger(o.pid) || o.pid < 1 || !o.boot || !me.boot) return false;
  if (o.boot !== me.boot) return Boolean(o.machine) && o.machine === me.machine;
  if (!o.ns || o.ns !== me.ns) return false;
  if (!alive(o.pid)) return true;
  const now = started(o.pid);
  return Boolean(o.start && now) && o.start !== now;
}

/** Takes `lock`, waiting until `until` for a living owner; resolves the words it holds. */
async function take(lock, until) {
  const mine = JSON.stringify({ ...self(), at: Date.now(), id: randomUUID() });
  for (;;) {
    try { await symlink(mine, lock); return mine; } catch (error) { if (error.code !== 'EEXIST') throw error; }
    const held = await readlink(lock).catch((error) => (error.code === 'ENOENT' ? null : ''));  // '': a folder, an older writer's
    if (held && gone(held)) {
      const over = `${lock}.over-${createHash('sha256').update(held).digest('hex').slice(0, 12)}`, claim = await take(over, until);
      try {
        // Only the holder of `over` removes this very owner's lock, so what is read here is what is removed
        if (await readlink(lock).catch(() => null) === held) { await unlink(lock); console.error(`world-routes: ${lock}: taken over from a writer that is gone (pid ${JSON.parse(held).pid}, since ${new Date(JSON.parse(held).at).toISOString()})`); }
      } finally { await give(over, claim); }
      continue;
    }
    if (Date.now() >= until) throw Error('world-route-update-busy');
    await new Promise(resolve => setTimeout(resolve, 25));
  }
}
const give = async (lock, mine) => { if (await readlink(lock).catch(() => null) === mine) await unlink(lock); };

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
  } finally { await give(lock, mine); }
}
