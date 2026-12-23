#!/usr/bin/env node
// Seats the creator whose edits the release probe measures (#9551), before the probe starts: the marked test person
// signs in by ticket (test-person.mjs), and the client the site serves is paired as the creator of the release checks'
// own standing world (`release-look`, made-worlds.mjs), in a folder of its own. The request is approved by its own code.
//
//   node tools/release/probe-creator.mjs --dir <folder> [--site https://soul.game]
//
// It leaves the folder as deploy/probe-edits.mjs reads it: `eden.mjs`, its home `.souls` (the creator's token, never
// printed) and `seat.json`: {ok: true}, or {ok: false, why}. It exits 1 when there is no seat; the probe then says its
// edits were not measured and why, and fails. It makes no world: without the standing world it says so.
import { mkdirSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { parseArgs } from 'node:util';
import { isMain } from '../lib/is-main.mjs';
import { sharedRun } from '../playtest/lib/served-run.mjs';
import { creatorSeat, ticketOwner } from '../playtest/rack-bay/staged.mjs';
import { STANDING_WORLD } from './made-worlds.mjs';

/** A reason as a public line may carry it: no pairing code, no creator grant, one short line. */
export const publicWhy = (e) => String(e?.message ?? e).split('\n')[0].replace(/creator-[0-9a-f]{8,}(-\d+)?/g, '<creator>').replace(/\b[A-Z0-9]{4}-[A-Z0-9]{4}\b/g, '<code>').replace(/https?:\/\/\S+/g, '<address>').slice(0, 200);

/** Seats the creator of the owner's `world` in `dir`; its client is ended again (the probe's first call starts it). */
export async function seatCreator(owner, { site, dir, world = STANDING_WORLD, seat = creatorSeat }) {
  const mine = await owner.post('/v1/worlds/mine');
  if (mine.status !== 200 || !Array.isArray(mine.body?.worlds)) throw new Error(`the test person's worlds could not be read (http ${mine.status})`);
  if (!mine.body.worlds.some((w) => w?.name === world)) throw new Error(`the test person owns no world named ${world}`);
  const god = await seat(`${site}/w/${world}/`, dir, owner);
  const connected = (await god('status')).connected === true;
  await god.quit();
  if (!connected) throw new Error('the creator was paired and its client did not connect');
}

export async function main(argv = process.argv.slice(2), env = process.env, { signIn = ticketOwner, seat = creatorSeat, world = STANDING_WORLD, say = console.log } = {}) {
  const { values: v } = parseArgs({ args: argv, options: { site: { type: 'string', default: 'https://soul.game' }, dir: { type: 'string' } } });
  if (!v.dir) { say('usage: probe-creator.mjs --dir <folder> [--site <origin>]'); return 2; }
  const dir = resolve(v.dir), site = v.site.replace(/\/$/, '');
  mkdirSync(dir, { recursive: true, mode: 0o700 });
  let owner = null, why = null;
  try { owner = await signIn(site, say, env); await seatCreator(owner, { site, dir, world, seat }); } catch (e) { why = publicWhy(e); }
  await owner?.close?.().catch(() => {});
  writeFileSync(join(dir, 'seat.json'), JSON.stringify(why ? { ok: false, why } : { ok: true }) + '\n');
  say(why ? `the release probe's creator has no seat: ${why}` : `the release probe's creator is seated in ${world}`);
  return why ? 1 : 0;
}

if (isMain(import.meta.url)) { const code = await main(); await sharedRun().stop(); process.exit(code); }
