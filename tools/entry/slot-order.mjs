// A kind's slots in the order worlds know them by (#9497).
//
//   node tools/entry/slot-order.mjs          list the places added at the end of an entry (cases/slot-order.json); exit 1
//                                            and nothing written if an entry's order is refused
//
// A slot's number is its place in the entry (1, 2, ...), and a body or a thing in it is recorded under that number. So a
// world that has the entry keeps its old one for good once a listed slot gets another number or is gone (`worldd entries`:
// `entries.slot-renumbered`, `entries.slot-removed`). The check gate (check.mjs, `slot-order`) holds an entry to the list.
import {readFileSync, writeFileSync} from 'node:fs';
import {fileURLToPath} from 'node:url';
import {isMain} from '../lib/is-main.mjs';
import * as F from './format.mjs';

const FILE = new URL('./cases/slot-order.json', import.meta.url);
export const LIST = JSON.parse(readFileSync(FILE, 'utf8'));

const q = names => names.map(n => `"${n}"`).join(', ');

/** What is wrong with the order `now` of a kind's slots, held to the listed order `was`, each fault by the slot's name. */
export function orderFindings(kind, now, was = LIST.slots[kind] ?? []) {
  const out = [], listed = new Set(was), kept = was.filter(s => now.includes(s));
  const add = (slot, reason, fix) => out.push({rule: 'slot-order', form: null, field: slot, path: `slots.${slot}`, reason, fix});
  const held = 'so every world that has this entry would keep its old one for good';
  // The way out of a list that is ahead of the releases: a place on main that no world outside a test has yet.
  const unless = slot => `. Only if no release has "${slot}" (this file at the newest v* tag does not name it): correct the kind's line in tools/entry/cases/slot-order.json by hand and say so in the pull request, for only its reviewer checks that edit`;
  const renamed = new Set();
  was.forEach((slot, i) => {
    if (now.includes(slot)) return;
    const next = now[i] !== undefined && !listed.has(now[i]) ? now[i] : null;
    if (next) renamed.add(next);
    add(slot, next ? `slot "${slot}" (number ${i + 1}) is renamed "${next}": a world has things and bodies in "${slot}", ${held}`
      : `slot "${slot}" (number ${i + 1}) is removed: a world may have a thing or a body in it, ${held}`,
    (next ? `keep the name "${slot}"; what people read is the entry's text` : `put "${slot}" back as number ${i + 1}`) + unless(slot));
  });
  const last = now.findLastIndex(s => listed.has(s));
  now.slice(0, last + 1).forEach((slot, i) => {
    if (listed.has(slot) || renamed.has(slot)) return;
    const after = now.slice(i + 1).find(s => listed.has(s));
    add(slot, `new slot "${slot}" is written before "${after}", which worlds have as number ${was.indexOf(after) + 1} and would now be number ${now.indexOf(after) + 1}, ${held}`,
      `write "${slot}" after "${was.at(-1)}", at the end of the slots; in an entry with a "from" line, run tools/entry/activity.mjs on that short file again, which puts it there${unless(after)}`);
  });
  const order = now.filter(s => listed.has(s));
  const moved = kept.filter((s, i) => order[i] !== s);
  if (moved.length) add(moved[0], `slots ${q(moved)} changed places among themselves, and worlds have them by number, ${held}`, `keep the listed order: ${q(kept)}${unless(moved[0])}`);
  return out;
}

/** `slots` (a table, by name) in the order worlds know a kind's by: the listed ones first, then the new ones as they
 *  come. As they are for a kind that is not listed, and where a listed one is gone: the check names that where it is. */
export function inListedOrder(kind, slots, was = LIST.slots[kind] ?? []) {
  if (was.some(s => !Object.hasOwn(slots, s))) return slots;
  return {...Object.fromEntries(was.map(s => [s, slots[s]])), ...slots};
}

/** The kinds a release did renumber, with every slot kept, and what worlds made before it still have. */
export function renumberedBefore(kind, now) {
  return LIST.renumbered.filter(r => r.kind === kind).map(r => {
    const slot = r.was.find((s, i) => now[i] !== s);
    return {
      rule: 'slot-renumbered', form: null, field: slot, path: `slots.${slot}`,
      reason: `${r.release} moved "${slot}" from number ${r.was.indexOf(slot) + 1} to ${now.indexOf(slot) + 1}: a world that had the entry before keeps its old one (#${r.issue})`,
      fix: 'leave the order as it is: worlds made since have this one',
    };
  });
}

/** The list with each entry's places added at its end, and what is refused. */
export function listed(entries, list = LIST) {
  const slots = {...list.slots}, findings = [];
  for (const e of entries) {
    const now = Object.keys(e.slots ?? {}), bad = orderFindings(e.kind, now, slots[e.kind] ?? []);
    if (bad.length) findings.push(...bad.map(f => ({kind: e.kind, ...f})));
    else if (now.length) slots[e.kind] = now;
  }
  return {list: {...list, slots}, findings};
}

/** The list's text: one line for each kind, by name, so two changes to it meet only where they name one kind. */
export function text(list) {
  const rows = Object.keys(list.slots).sort().map(k => `    ${JSON.stringify(k)}: [${list.slots[k].map(s => JSON.stringify(s)).join(', ')}]`);
  return `{\n  "_": ${JSON.stringify(list._)},\n  "renumbered": [\n${list.renumbered.map(r => `    ${JSON.stringify(r)}`).join(',\n')}\n  ],\n  "slots": {\n${rows.join(',\n')}\n  }\n}\n`;
}

if (isMain(import.meta.url)) {
  const kinds = fileURLToPath(new URL('../../content/kinds', import.meta.url));
  const entries = F.loadDir(kinds).map(f => F.parseEntry(readFileSync(f, 'utf8')).entry).filter(Boolean);
  const {list, findings} = listed(entries);
  for (const f of findings) console.log(JSON.stringify(f));
  if (!findings.length) writeFileSync(FILE, text(list));
  console.log(JSON.stringify({kinds: Object.keys(list.slots).length, refused: findings.length, ok: !findings.length}));
  process.exitCode = findings.length ? 1 : 0;
}
