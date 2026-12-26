// The machines list and the one check of a route's gateway (#6537, worlds on more than one machine), for every reader
// of the routes file (`souls/world-routes/1`): the viewers' origin and the agents' relay
// (v2/tools/origin/world-routes.mjs, which says what the list holds), this launcher's fence (cutover.mjs) and the
// chat-app connector's worlds (v2/tools/ops/proxy/mcp-worlds.mjs). One copy: it lives here because nothing outside v2/
// may import from v2/; v2's install carries it beside world-routes.mjs. It imports nothing but Node's own.
// It also holds what every reader and writer of that file shares: the last good table (`keptRoutes`) and the lock (`tryLock`).
import { createHash, randomUUID } from 'node:crypto';
import { closeSync, fstatSync, openSync, readFileSync, readlinkSync, symlinkSync, unlinkSync } from 'node:fs';
import { hostname } from 'node:os';

export const MACHINES = '/etc/souls/machines.json';
export const local = (host) => host === 'localhost' || host === '[::1]' || /^127\.(?:\d{1,3}\.){2}\d{1,3}$/.test(host);
const MACHINE = /^[a-z][a-z0-9-]{0,31}$/;
const ipv4 = (s) => typeof s === 'string' && /^(?:0|[1-9]\d{0,2})(?:\.(?:0|[1-9]\d{0,2})){3}$/.test(s) && s.split('.').every(n => Number(n) <= 255);
const port = (n) => Number.isSafeInteger(n) && n >= 1 && n <= 65535;

const refuse = (why) => Object.assign(Error('machines-unconfigured'), { why });

/**
 * The machines list: `{ here, machines: { <name>: { address, origin, memory_bytes, accepts } } }` (`origin` is that
 * machine's own viewers' origin, `http://<address>:<origin_port>`), or null when there is no list (the file is
 * absent): one machine, as before. A list that is present and wrong, or that does not list this machine's own name
 * (`here`, SOULS_MACHINE), throws `machines-unconfigured` with `why`. So does one that is not root's alone: the file
 * must be owned by root and writable by neither its group nor others, since whoever can write it names the addresses
 * every reader dials. `owner` is the uid that must own it: 0, or SOULS_MACHINES_OWNER, which a test or a stand-in that
 * does not run as root sets to its own.
 */
export function readMachines(file = process.env.SOULS_MACHINES || MACHINES, here = process.env.SOULS_MACHINE, { owner = Number(process.env.SOULS_MACHINES_OWNER ?? 0) } = {}) {
  let text;
  try {
    const fd = openSync(file, 'r');
    try {
      // the same open file is checked and read, so it cannot be swapped between the two
      const st = fstatSync(fd);
      if (!st.isFile()) throw refuse('not a file');
      if (!Number.isSafeInteger(owner) || st.uid !== owner) throw refuse(owner === 0 ? 'not owned by root' : `not owned by uid ${owner}`);
      if (st.mode & 0o022) throw refuse('writable by its group or by others');
      text = readFileSync(fd, 'utf8');
    } finally { closeSync(fd); }
  } catch (error) { if (error.code === 'ENOENT') return null; throw error.why ? error : refuse(`unreadable (${error.code ?? 'error'})`); }
  let value;
  try { value = JSON.parse(text); } catch { throw refuse('not JSON'); }
  if (!value || value.schema !== 'souls/machines/1' || !value.machines || typeof value.machines !== 'object' || Array.isArray(value.machines)) throw refuse('not a souls/machines/1 list');
  const machines = Object.create(null), seen = new Set();
  for (const [name, m] of Object.entries(value.machines)) {
    if (!MACHINE.test(name) || !m || typeof m !== 'object' || !ipv4(m.address) || seen.has(m.address) || !Number.isSafeInteger(m.memory_bytes) || m.memory_bytes <= 0
      || typeof m.accepts !== 'boolean' || (m.origin_port !== undefined && !port(m.origin_port))) throw refuse(`a machine's entry is wrong (${MACHINE.test(name) ? name : 'its name'})`);
    seen.add(m.address);
    machines[name] = { address: m.address, origin: `http://${m.address}:${m.origin_port ?? 7320}`, memory_bytes: m.memory_bytes, accepts: m.accepts };
  }
  if (typeof here !== 'string' || !machines[here]) throw refuse('this machine (SOULS_MACHINE) is not in the list');
  return { here, machines };
}

/**
 * The one check of a route's gateway, for every reader: `{ host, port, origin, machine, here }` when it may be dialled,
 * else null. `machine` is the route's machine (null with no list); `here` is whether that is this machine. Accepted:
 * `http://<host>[:<port>]` and nothing after it, where the host is loopback (or this machine's own listed address) for
 * a world here, and exactly the listed address of the machine the route names for a world on another. `machines` is
 * readMachines' value (null: no list, so loopback only and no route may name a machine).
 */
export function gatewayOf(entry, machines = null) {
  if (!entry || typeof entry !== 'object' || typeof entry.gateway !== 'string') return null;
  let u;
  try { u = new URL(entry.gateway); } catch { return null; }
  if (u.protocol !== 'http:' || u.username || u.password || u.search || u.hash || u.pathname !== '/' || entry.gateway !== u.origin) return null;
  let machine = null, here = true;
  if (entry.machine !== undefined) {
    if (typeof entry.machine !== 'string' || !machines || !Object.hasOwn(machines.machines, entry.machine)) return null;
    machine = entry.machine; here = machine === machines.here;
  } else if (machines) machine = machines.here;
  const listed = machine === null ? null : machines.machines[machine].address;
  if (here ? !local(u.hostname) && u.hostname !== listed : u.hostname !== listed) return null;
  return { host: u.hostname, port: u.port ? Number(u.port) : null, origin: u.origin, machine, here };
}

/**
 * Where the launcher and the connector dial a route's gateway, `{ host, port }`, else null: what `gatewayOf` accepts,
 * with a port, narrowed to what they dialled before the list existed. A world here: `http://127.0.0.1:<port>` or
 * `http://localhost:<port>` only, dialled at 127.0.0.1 (no other loopback address), or, with a list, this machine's own
 * listed address. A world on another listed machine: that machine's listed address.
 */
export function dialOf(entry, machines = null) {
  const g = gatewayOf(entry, machines);
  if (!g || !g.port) return null;
  if (g.here && (g.host === '127.0.0.1' || g.host === 'localhost')) return { host: '127.0.0.1', port: g.port };
  return machines && g.host === machines.machines[g.machine].address ? { host: g.host, port: g.port } : null;
}

/**
 * The list for a program that keeps serving when it is wrong: `{ machines, problem }`. `problem` is null, or why a
 * list that is present was refused; `machines` is then null, so only a world here on loopback is dialled and a route
 * that names a machine is dialled nowhere. The caller logs `problem` and shows it on its gauge.
 */
export function machinesOrProblem(file, here) {
  try { return { machines: readMachines(file, here), problem: null }; } catch (error) { return { machines: null, problem: error.why ?? 'unreadable' }; }
}

/**
 * The routes file as a program that goes on serving reads it: `read()` gives the table or throws; the answer is a
 * function that reads it again each time and, only while it cannot be read (cut, empty, missing), gives the last good
 * table this program read (`kept()` says so). With none yet it throws, as `read` does. Said once when it begins and once
 * when it is over.
 *
 * Why the kept table is safe: a writer reads the file first and refuses while it is unreadable
 * (v2/tools/ops/proxy/route-config.mjs), so no world is made, moved or archived meanwhile, and one good table later the
 * kept one is never looked at again. It can lack only a change made between this program's last read and the damage; a
 * world is stopped and fenced against a start before its row says archived (v2/tools/ops/archive-world.mjs), so its old
 * gateway refuses whatever such a table still says.
 */
export function keptRoutes(read, { file, log = (line) => console.error(line) } = {}) {
  let good = null, bad = false;
  const table = () => {
    let value;
    try { value = read(); } catch (error) {
      if (!bad) log(`world-routes: ${file} cannot be read (${error.code ?? error.message}): ${good ? 'the last good table stays until it can' : 'there is no table yet, so no world of it is served'}`);
      bad = true;
      if (!good) throw error;
      return good;
    }
    if (bad) log(`world-routes: ${file} reads again`);
    bad = false;
    return (good = value);
  };
  table.kept = () => bad;
  return table;
}

// The lock of the routes file's writers is a symbolic link whose target is not a path but its owner's words (pid, when
// that process started, the boot, the pid namespace, the machine), so it is taken and signed in one step and any reader can
// say whose it is. A writer killed in between leaves it; the next one takes it over only when that owner is surely gone:
// - the machine has started again since (another boot id of the same machine), or
// - in the same boot and the same pid namespace, no process has that pid, or the one that has it started at another time.
// Whatever cannot be told (another namespace or machine, a folder an older writer left, words that do not read) is taken
// for a living writer. A take-over is itself held by such a lock, named after the dead owner, so of several that find it
// only one removes it.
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

/** The words `lock` holds: null when it is free, '' when it is not such a link (a folder an older writer left). */
const heldBy = (lock) => { try { return readlinkSync(lock); } catch (error) { return error.code === 'ENOENT' ? null : ''; } };

/** One try at `lock`: the words it now holds, or null while another has it. The caller waits, tries again and gives up. */
export function tryLock(lock) {
  const mine = JSON.stringify({ ...self(), at: Date.now(), id: randomUUID() });
  const link = () => { try { symlinkSync(mine, lock); return true; } catch (error) { if (error.code !== 'EEXIST') throw error; return false; } };
  if (link()) return mine;
  const held = heldBy(lock);
  if (!held || !gone(held)) return null;
  const over = `${lock}.over-${createHash('sha256').update(held).digest('hex').slice(0, 12)}`, claim = tryLock(over);
  if (!claim) return null;
  try {
    // only the holder of `over` removes this very owner's lock, so what is read here is what is removed
    if (heldBy(lock) === held) { unlinkSync(lock); console.error(`world-routes: ${lock}: taken over from a writer that is gone (pid ${JSON.parse(held).pid}, since ${new Date(JSON.parse(held).at).toISOString()})`); }
  } finally { unlock(over, claim); }
  return link() ? mine : null;
}
/** Gives `lock` back, if it is still the one `mine` names. */
export function unlock(lock, mine) { if (heldBy(lock) === mine) unlinkSync(lock); }
