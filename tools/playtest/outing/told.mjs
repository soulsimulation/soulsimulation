#!/usr/bin/env node
// What each agent of an outing (outing.mjs) typed and read, from its session: the words it said in the world, the help pages it
// opened, every refusal word for word, every command that was not the client's own (an agent that goes looking into files has
// not been told enough), and the times it waited longer than 30 s with nothing coming in.
//   node tools/playtest/outing/told.mjs <run folder>
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { isMain } from '../../lib/is-main.mjs';

const text = (c) => (typeof c === 'string' ? c : (c ?? []).map((x) => x.text ?? '').join('\n'));
const lines = (f) => { try { return readFileSync(f, 'utf8').split('\n').filter(Boolean).map((l) => JSON.parse(l)); } catch { return []; } };
const CLIENT = /^(?:sleep [\d.]+; *)?node \S*\.souls\/soul\.mjs(?: |$)/;

/** One agent's events → {commands, help, foreign, refusals, silent}. */
export function toldOf(events) {
  const calls = new Map(), out = { commands: 0, help: [], foreign: [], refusals: [], stands: [], silent: [] };
  let last = null;
  for (const e of events) {
    for (const c of Array.isArray(e.message?.content) ? e.message.content : []) {
      if (e.type === 'assistant' && c.type === 'tool_use') {
        const cmd = c.input?.command ?? `${c.name} ${c.input?.file_path ?? ''}`; calls.set(c.id, { at: e.at, cmd });
        if (c.name === 'Bash' && CLIENT.test(cmd)) { out.commands++; const h = /soul\.mjs (?:\w+ )?help(.*)$/.exec(cmd); if (h) out.help.push([e.at, h[1].trim()]); }
        else if (!/\/tasks\/\w+\.output$/.test(cmd)) out.foreign.push([e.at, cmd.slice(0, 200)]);
      }
      if (e.type === 'user' && c.type === 'tool_result') {
        const said = text(c.content), k = calls.get(c.tool_use_id);
        for (const line of said.split('\n')) if (/"ok":\s*false|"status":"paused"|"phase":"(?:refused|failed)"/.test(line)) {
          let j = null; try { j = JSON.parse(line.slice(line.indexOf('{'))); } catch { /* cut short */ }
          out.refusals.push([k?.at ?? e.at, k?.cmd.replace(/^.*soul\.mjs /, '').slice(0, 220) ?? '', j?.code ?? j?.receipt?.code ?? j?.plan?.reason ?? '', String(j?.detail ?? j?.plan?.detail ?? j?.say ?? line).slice(0, 400), j?.try ? `try: ${typeof j.try === "string" ? j.try : JSON.stringify(j.try)}` : '']);
        }
        for (const m of said.matchAll(/\{"v":1,"kind":"member","what":"ride-[^\n]*/g)) out.stands.push([e.at, m[0].slice(0, 400)]);
        // a listener's line that ends an act or a plan badly
        for (const m of said.matchAll(/\{"v":1,"kind":"(?:act-end|plan)[^\n]*/g)) if (/"phase":"(?:refused|failed)"|"paused"/.test(m[0])) out.refusals.push([e.at, '(told by the listener)', '', m[0].slice(0, 500), '']);
      }
    }
    if (last != null && e.at - last > 30) out.silent.push([last, Math.round(e.at - last)]);
    last = e.at;
  }
  return out;
}

if (isMain(import.meta.url)) {
  const dir = process.argv[2], said = lines(join(dir, 'said.jsonl')), heard = lines(join(dir, 'heard.jsonl')), names = [...new Set(said.filter((s) => s.who === 'owner').map((s) => s.to))];
  console.log('IN THE WORLD'); for (const h of heard) console.log(`  ${h.at} ${h.who}: ${h.words}`);
  for (const n of names) {
    const t = toldOf(lines(join(dir, `${n}.jsonl`)));
    console.log(`\n${n.toUpperCase()}: ${t.commands} client commands; help: ${t.help.map(([a, h]) => `${h || '(index)'} ${a}`).join(', ')}`);
    for (const [k, v] of [['not the client', t.foreign], ['refused', t.refusals], ['told that the ride stands', t.stands], ['nothing came for (from, seconds)', t.silent]]) { console.log(`  ${k}:`); for (const r of v) console.log(`    ${r.filter((x) => x !== '').join(' | ')}`); }
    console.log('  to its owner:'); for (const s of said.filter((x) => x.who === n && x.words.length > 120)) console.log(`    ${s.at} ${s.words.replace(/\s+/g, ' ')}`);
  }
}
