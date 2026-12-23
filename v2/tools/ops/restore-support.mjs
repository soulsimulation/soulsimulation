#!/usr/bin/env node
// Whether a support folder is of the template a restored world was made from (#9562): world-restore.sh asks it of each
// template it finds, before it keeps a restore. It is what the world's own start checks (worldd's `fork_support`): the
// support's `boot` names the hash of the world's own facts and, one for one, the kinds the world's own header pins.
//
//   node restore-support.mjs <restored folder> <support folder>    exits 0 when it is, 1 with why it is not
//
// The restored folder's facts.json must be the world's own, from its stores: the caller refuses when they were not there.
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { isMain } from './is-main.mjs';
import { record } from './place-created-world.mjs';

const MOST = 16 * 1024 * 1024;

/** Null when `support` is of the template the world in `world` was made from, else why not. */
export function misfit(world, support) {
  const read = (d, f) => { try { return readFileSync(join(d, f)); } catch { return null; } };
  const facts = read(world, 'facts.json'), header = read(world, 'header'), boot = read(support, 'boot');
  if (!facts || !header) return `the world has no ${facts ? 'header' : 'facts.json'}`;
  if (!boot) return 'the template\'s fork has no boot';
  let names, kinds;
  try { names = record(boot, MOST); kinds = record(header, MOST).get(6); } catch { return 'its boot or the world\'s header does not read'; }
  if (!Buffer.isBuffer(names.get(2)) || !names.get(2).equals(createHash('sha256').update(facts).digest())) return 'made from other facts';
  const its = names.get(3);
  if (!Array.isArray(its) || !Array.isArray(kinds)) return 'its boot or the world\'s header names no kinds';
  const have = new Set(its), other = kinds.filter((k) => !have.has(k)).length;
  if (other || its.length !== kinds.length) return `the same facts, but ${other || Math.abs(its.length - kinds.length)} of its kinds are at another revision, or not among the world's`;
  return its.every((k, i) => k === kinds[i]) ? null : 'the same kinds in another order';
}

if (isMain(import.meta.url)) {
  const [world, support] = process.argv.slice(2);
  if (!support) { console.error('usage: restore-support.mjs <restored folder> <support folder>'); process.exit(2); }
  const why = misfit(world, support);
  if (why) { console.log(why); process.exit(1); }
}
