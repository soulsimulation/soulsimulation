#!/usr/bin/env node
// A new local world takes the time zone of the computer it is made on (#11306), so an afternoon there is an afternoon in
// the world. worldd reads `time_zone` from `world.json` at each start (#8250) and lights a world without one by New York.
//
//   node zone.mjs <world.json>    once, at the world's birth: names the zone in it, and says which. A world that names one
//                                 keeps it, and one that is there already is never given one by run.sh.
import { existsSync, readFileSync, realpathSync, renameSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { isMain } from '../../../tools/lib/is-main.mjs';

/**
 * This computer's zone, by a name worldd finds in the tz database: `$TZ`, the file /etc/localtime is a link to, or what
 * node says of itself (by an old name now and then: `Asia/Calcutta`). Null when the database has none of them, as in a
 * container without one. `$TZDIR` is not asked: a copy's worldd gets none of the shell's environment.
 */
export function zoneHere({ env = process.env, link = '/etc/localtime', root = '/usr/share/zoneinfo', says = Intl.DateTimeFormat().resolvedOptions().timeZone } = {}) {
  let linked = null;
  try { linked = realpathSync(link).split('/zoneinfo/')[1] ?? null; } catch { /* no such file: a container */ }
  const known = (z) => typeof z === 'string' && z.length <= 64 && /^[A-Za-z0-9_+-]+(\/[A-Za-z0-9_+-]+)*$/.test(z)
    && existsSync(join(root, z));
  return [env.TZ?.replace(/^:/, ''), linked, says].find(known) ?? null;
}

/** `text`, a world.json, with `zone` named in it: everything else stays as it is written. One that names a zone keeps it. */
export function withZone(text, zone) {
  if (JSON.parse(text).time_zone !== undefined) return text;
  return text.replace(/^\s*\{/, `{"time_zone": ${JSON.stringify(zone)}, `);
}

if (isMain(import.meta.url)) {
  const file = process.argv[2], zone = zoneHere();
  if (!zone) console.log("the world's day is New York's: this computer names no time zone (TZ=Europe/Lisbon before the command names one)");
  else {
    writeFileSync(`${file}.new`, withZone(readFileSync(file, 'utf8'), zone));
    renameSync(`${file}.new`, file);
    console.log(`the world's day is this computer's: ${zone}`);
  }
}
