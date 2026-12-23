// Trial, never merged (#9697): every command a seat's fake chat sent, with its time from the event's start, its code and,
// for a refusal, the world's words; then what each thing's state was over time, and what was left at the end.
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { codeOf } from '../../tools/playtest/rehearsal/steps.mjs';
import { commandsOf } from '../../tools/playtest/rehearsal/table.mjs';
const d = process.argv[2], r = JSON.parse(readFileSync(join(d, 'run.json'), 'utf8'));
const name = (s) => Object.entries(r.things).reduce((t, [k, id]) => t.replaceAll(id, `{${k}}`), s);
for (const f of readdirSync(join(d, 'seats')).filter((x) => x.endsWith('.jsonl')).sort()) {
  const soul = f.split('.')[0], events = readFileSync(join(d, 'seats', f), 'utf8').trim().split('\n').map((l) => JSON.parse(l));
  console.log(`== ${soul}`);
  for (const c of commandsOf(events, soul)) {
    const code = codeOf(c.answer), refusal = code || c.answer?.ok === false;
    console.log(`${Math.round((c.at - r.startAt) / 1000)} s  ${name(c.words.join(' ')).slice(0, 110)}  -> ${code ?? (c.answer === null ? 'no json' : 'ok')}${refusal ? `  ${name(c.text).replace(/\s+/g, ' ').slice(-700)}` : ''}`);
  }
}
for (const s of r.scripted) { console.log(`== ${s.soul} (scripted: ${s.part})`); for (const x of s.did) console.log(`${x.s} s  ${name(x.did)}  -> ${x.code ?? 'ok'} (tries ${x.tries})`); }
console.log('== watched'); for (const w of r.watched) console.log(name(JSON.stringify(w)).slice(0, 700));
console.log('== after', JSON.stringify(r.after)); console.log('== left', name(JSON.stringify(r.left))); console.log('== after check', name(JSON.stringify(r.afterCheck ?? null)));
