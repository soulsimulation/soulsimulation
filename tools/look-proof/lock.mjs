// One browser at a time across the runs that share a folder (#9590): the lock is a directory, made in one step or not at all.
import { mkdirSync, renameSync, rmdirSync, statSync, utimesSync } from 'node:fs';

export const STALE_MS = 10 * 60_000;
const stat = (p) => { try { return statSync(p); } catch { return null; } };
/** Takes the lock if it is free or stale; the release, or null when another run holds it. */
export function tryLock(dir, now = Date.now()) {
  const held = stat(dir);
  if (held && now - held.mtimeMs > STALE_MS) {
    // moved aside first: of two runs that find it stale only one moves it, and neither removes a lock taken since
    const aside = `${dir}.stale-${process.pid}`;
    try { if (stat(dir)?.ino === held.ino) { renameSync(dir, aside); rmdirSync(aside); } } catch { /* another run was first */ }
  }
  try { mkdirSync(dir); } catch (e) { if (e.code === 'EEXIST') return null; throw e; }
  const mine = stat(dir)?.ino, beat = setInterval(() => { try { if (stat(dir)?.ino === mine) utimesSync(dir, new Date(), new Date()); } catch { /* gone */ } }, 60_000);
  beat.unref();
  let done = false;
  return () => { if (done) return; done = true; clearInterval(beat); try { if (stat(dir)?.ino === mine) rmdirSync(dir); } catch { /* gone */ } };
}
/** Waits for the lock; it is given back when the process ends, however it ends (but a kill -9, after which it goes stale). */
export async function takeLock(dir, { every = 5000, say = () => {} } = {}) {
  let release, told = false;
  while (!(release = tryLock(dir))) { if (!told) { say('waiting for the browser turn'); told = true; } await new Promise((r) => setTimeout(r, every)); }
  process.once('exit', release);
  for (const s of ['SIGINT', 'SIGTERM', 'SIGHUP']) process.once(s, () => { release(); process.exit(1); });
  return release;
}
