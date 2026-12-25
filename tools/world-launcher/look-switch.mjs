#!/usr/bin/env node
// A world's new look (apps/web rendering/look) switched on or off without a release: one small file beside the cutover
// binding, `{"<slug>": "on" | "off"}`, which the launcher reads again within a second of a change. The page's inline config
// then says `look: "on"` or `look: "off"`, and the page follows it from its next load on. A world not named follows the page's own default.
//   sudo node tools/world-launcher/look-switch.mjs [--file /etc/souls/look-switch.json] <slug> on|off|default
//   sudo node tools/world-launcher/look-switch.mjs                      what the file says now
// `on` is refused for a slug that is no world of the binding, its routes table or the registry. `off` and `default` are the way back
// and always work: a slug not found there is only warned about, as those lists may be what is damaged. Only root writes the file.
import { chmodSync, copyFileSync, readFileSync, renameSync, statSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { isMain } from '../lib/is-main.mjs';
import { bindingsOf } from './cutover.mjs';

export const LOOK_SWITCH = '/etc/souls/look-switch.json';
const MOST = 64 * 1024, SAYS = { on: 'on', off: 'off' }, SLUG = /^[a-z0-9][a-z0-9-]{0,62}$/;

/** The file's own words for each world, as `on` and `off` only; the rest is counted in `strange`. Throws when it is no such file. */
export function readLooks(file) {
  const st = statSync(file); if (!st.isFile()) throw Error('not a file'); if (st.size > MOST) throw Error('too large');
  const value = JSON.parse(readFileSync(file, 'utf8'));
  if (!value || typeof value !== 'object' || Array.isArray(value)) throw Error('not an object of worlds');
  const looks = new Map(); let strange = 0;
  for (const [slug, says] of Object.entries(value)) if (typeof says === 'string' && Object.hasOwn(SAYS, says)) looks.set(slug, SAYS[says]); else strange++;
  return { looks, strange };
}

/** `of(slug)`: what a world's page is told, `{look: 'on'}`, `{look: 'off'}` or `{}` (the page's own default). The launcher asks for
 *  worlds it serves, so a name in the file that is no world reaches nobody. No file is the usual state and says nothing in the
 *  log. One that is empty, damaged or cannot be read: `{}` for every world, and one line for each state it is found in. Never throws. */
export function lookSwitch({ file = LOOK_SWITCH, log = () => {}, now = () => performance.now() } = {}) {
  let looks = new Map(), seen = null, checked = -Infinity;
  const read = () => {
    if (now() - checked < 1000) return;
    checked = now();
    let key = null, problem = null;
    try { const st = statSync(file); key = `${st.ino}:${st.size}:${st.mtimeMs}:${st.ctimeMs}`; } catch (e) { if (e.code !== 'ENOENT') key = problem = String(e.code); }
    if (key === seen) return;
    const had = seen !== null; seen = key; looks = new Map();
    if (key !== null && !problem) try {
      const found = readLooks(file); looks = found.looks;
      log(`look switch: ${looks.size} world(s) named${found.strange ? `; ${found.strange} neither "on" nor "off", left out` : ''}`);
    } catch (e) { problem = e.code ?? (e instanceof SyntaxError ? 'no JSON' : e.message); }
    if (problem) log(`look switch: ${file} cannot be used (${problem}); every world follows its page's own default`);
    else if (key === null && had) log(`look switch: ${file} is gone; every world follows its page's own default`);
  };
  return { of(slug) { read(); const look = looks.get(slug); return look ? { look } : {}; } };
}

/** The file's worlds with `slug` set to `on` or `off`, or taken out (`default`). */
export const switchedLook = (looks, slug, says) => {
  const { [slug]: _, ...others } = Object.fromEntries(looks);
  return says === 'default' ? others : { ...others, [slug]: SAYS[says] };
};

if (isMain(import.meta.url)) { // production runs it through /srv/sim-worlds/production, a link to the live release
  const argv = process.argv.slice(2), arg = (name, fallback) => { const i = argv.indexOf(name); return i < 0 ? fallback : argv.splice(i, 2)[1]; };
  const file = arg('--file', LOOK_SWITCH), bindingFile = arg('--binding', '/etc/souls/cutover-binding.json'), data = arg('--data', '/srv/sim-worlds-data/production'), [slug, says] = argv;
  const now = () => { try { return readLooks(file).looks; } catch (e) { if (e.code !== 'ENOENT') console.error(`${file} could not be used (${e.code ?? e.message})`); return e.code === 'ENOENT' ? new Map() : null; } };
  /** What a damaged file said of the other worlds is not lost unseen: it is kept beside it. */
  const setAside = () => { try { const st = statSync(file); if (!st.isFile() || st.size > 1 << 24) throw Error('nothing to keep'); copyFileSync(file, `${file}.damaged`); console.error(`it is written anew; what it said is in ${file}.damaged: set the other worlds again`); } catch { console.error('it is written anew: set the other worlds again'); } return new Map(); };
  if (!argv.length) { console.log(JSON.stringify(Object.fromEntries(now() ?? []))); process.exit(0); }
  if (argv.length !== 2 || !['on', 'off', 'default'].includes(says)) { console.error('usage: look-switch.mjs [--file <file>] [<slug> on|off|default]'); process.exit(2); }
  const worlds = new Set(), json = (path) => { try { return JSON.parse(readFileSync(path, 'utf8')); } catch { return null; } };
  try { for (const b of bindingsOf(json(bindingFile))) { if (b?.canonicalSlug) worlds.add(b.canonicalSlug); for (const s of Object.keys((b?.routesFile && json(b.routesFile)?.worlds) || {})) worlds.add(s); } } catch { /* no such list */ }
  try { for (const w of json(join(data, 'worlds.json'))?.worlds ?? []) worlds.add(w?.slug); } catch { /* no such list */ }
  if (!SLUG.test(slug)) { console.error(`${JSON.stringify(slug)} is no world's name; nothing changed`); process.exit(2); }
  if (!worlds.has(slug)) {
    if (says === 'on') { console.error(`no world ${JSON.stringify(slug)} found here; nothing changed`); process.exit(1); }
    console.error(`warning: no world ${JSON.stringify(slug)} found in the binding, the routes table or the registry; done as asked, check the name`);
  }
  const out = switchedLook(now() ?? setAside(), slug, says);
  writeFileSync(`${file}.new`, JSON.stringify(out, null, 1) + '\n', { flush: true }); chmodSync(`${file}.new`, 0o644); /* whatever root's umask */ renameSync(`${file}.new`, file);
  console.log(JSON.stringify(out));
}
