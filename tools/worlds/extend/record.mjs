// What `send` did in one world, kept beside the extension's file: which edits were its own, by the names it gave them, what
// each brought, and what the old things were that it changed. `undo` takes back these edits and no other, `send` goes on
// from here where it was cut short, and `back` knows from here what the world had before.
//
// An edit is known by its build's name and its step's (`big-town`, `things-12-1f0c9a7e`), which the world keeps with it
// through every undo and redo. The end of a step's name is the run's own, so no other run's edit has the same.
// Nothing here names the creator, their home or their client.
import { randomBytes } from 'node:crypto';
import { existsSync, readFileSync, renameSync, writeFileSync } from 'node:fs';

export const FORMAT = 'souls-extension-record/1';

/** The record's file for `world`, beside the extension's `file`. */
export const pathOf = (file, world) => `${file.replace(/\.json$/, '')}.${String(world).replace(/[^\w-]+/g, '_')}.record.json`;

/** A name that no other run has. */
export const runName = () => randomBytes(4).toString('hex');
/** A record not yet written to: `had`, the world's things and its ground before, `old`, what is changed of them. */
export const begun = ({ world, extension, ground, core, looks, had, over = {}, old, now = Date.now() }) =>
  ({ format: FORMAT, world, extension, run: runName(), begun: new Date(now).toISOString(), whole: false, taken_back: null, ground, core, looks, had, over, old, edits: [] });

/** The records of an extension's file on disk: `read(world)` (null when there is none) and `write(record)`, which leaves the one before or the new one, never half. */
export function onDisk(file) {
  return {
    path: (world) => pathOf(file, world),
    read(world) {
      const at = pathOf(file, world); if (!existsSync(at)) return null;
      let r; try { r = JSON.parse(readFileSync(at, 'utf8')); } catch (e) { throw Object.assign(new Error(`${at} can't be read (${e.message}): put it right or away; without it nothing is undone`), { code: 'extend.record' }); }
      if (r.format !== FORMAT || r.world !== world) throw Object.assign(new Error(`${at} is not the record of ${world}`), { code: 'extend.record' });
      return r;
    },
    write(r) { const at = pathOf(file, r.world); writeFileSync(`${at}.next`, JSON.stringify(r)); renameSync(`${at}.next`, at); },
  };
}
/** Records held in memory, for a run whose file nobody keeps. */
export function inMemory() { const all = new Map(); return { path: () => null, read: (world) => structuredClone(all.get(world) ?? null), write: (r) => { all.set(r.world, structuredClone(r)); } }; }
