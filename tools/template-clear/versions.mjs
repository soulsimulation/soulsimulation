#!/usr/bin/env node
// Which things of a world template are placed in an older version than the library's newest (#11337): when a thing is
// drawn anew under a new version, a template goes on with the old one until somebody changes it. A note, never a
// failure: an old version may be meant so. The kept proofs of old worlds are left out, as in clear.mjs.
//
//   node tools/template-clear/versions.mjs [template]     every template when none is named
import {readFileSync, readdirSync} from 'node:fs';
import {join, resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
import {isMain} from '../lib/is-main.mjs';
import {templates} from './clear.mjs';

const root = resolve(fileURLToPath(new URL('../..', import.meta.url))), KIT = join(root, 'packages/world-compiler/src/core-kit');

/** The newest version of each library thing, by the name a template places it under. */
export function newest(defs = readdirSync(KIT).filter((f) => f.endsWith('.json')).flatMap((f) => JSON.parse(readFileSync(join(KIT, f), 'utf8')))) {
  const out = new Map();
  for (const d of defs) if (d?.schema === 'def/1' && d.name.startsWith('core-')) { const name = `core/${d.name.slice(5)}`; out.set(name, Math.max(out.get(name) ?? 0, d.version)); }
  return out;
}

/** What `template` (its JSON) places in an older version: `{def, newest, things}`, `things` the names it gives them. */
export function older(template, kit) {
  const out = new Map();
  for (const op of (template.batches ?? []).flatMap((b) => b.ops ?? [])) {
    const [, name, version] = /^(core\/[^@]+)@(\d+)$/.exec(op.def ?? '') ?? [], top = kit.get(name);
    if (op.op !== 'place' || !(top > Number(version))) continue;
    if (!out.has(op.def)) out.set(op.def, {def: op.def, newest: top, things: []});
    out.get(op.def).things.push(op.name ?? '(no name)');
  }
  return [...out.values()].sort((a, b) => (a.def < b.def ? -1 : 1));
}

export const say = (template, o) => `${template}: ${o.things.length} × ${o.def}, the newest is @${o.newest}: ${o.things.slice(0, 4).join(', ')}${o.things.length > 4 ? ` and ${o.things.length - 4} more` : ''}`;
/** Every line there is to say today. */
export const notes = (named = templates(), kit = newest()) => named.flatMap((t) => older(JSON.parse(readFileSync(join(root, `worlds/templates/${t}.json`), 'utf8')), kit).map((o) => say(t, o)));

if (isMain(import.meta.url)) console.log(notes(process.argv[2] ? [process.argv[2]] : undefined).join('\n') || 'every template places the newest versions');
