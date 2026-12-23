// Trial only (#9480): each thing in Eden whose act seeks another thing is asked from afar; a refusal `out-of-reach` that
// names a place to stand is walked to, and the same act asked again.
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { catalog, entriesIn, finish, judge, run, settle } from '../tools/client-eval/every-act.mjs';
const dir = process.argv[2], until = Date.now() + Number(process.argv[3]) * 60_000, EACH = 9;
const scrub = (t) => String(t ?? '').replace(/[0-9a-f]{32}-\d+/g, '<id>');
const jobs = [], rows = [];
let n = 7; const rnd = () => ((n = (n * 48271) % 2147483647) / 2147483647);
let log9480 = null;
const told = (id) => { log9480 ??= execFileSync('find', [join(dir, 'world'), '-name', 'worldd.log'], { encoding: 'utf8' }).split('\n')[0]; const c = id.split('-')[1];
  const l = readFileSync(log9480, 'utf8').split('\n').filter((x) => x.startsWith(`STAND9480\t${c}\t`)).at(-1)?.split('\t'); return l ? { ground: l[2] === 'true', x: Number(l[3]) / 1e6, z: Number(l[4]) / 1e6, gap: Number(l[5]), reach: Number(l[6]), sameFloor: l[7] === 'true', height: Number(l[8]) } : null; };
const why = (id) => { told(id); return readFileSync(log9480, 'utf8').split('\n').filter((x) => x.startsWith(`NOSTAND9480\t${id.split('-')[1]}\t`)).at(-1)?.split('\t')[2] ?? 'unsaid'; };
const codeOf = (a) => { const v = judge(a); return v.result === 'done' ? 'done' : v.code ?? v.why; };
async function one(s, j) {
  const act = `${j.form}:${j.id}`, ask = async () => finish(s, await s.cli('act', act, '--wait'));
  let near = (await s.cli('inspect', j.id))?.distance ?? null; near = near?.metres ?? near;
  const a = await ask(), first = codeOf(a), said = scrub(a?.detail ?? a?.receipt?.answers?.at(-1)?.detail).slice(0, 170);
  const row = { kind: j.kind, thing: j.id.split('-')[1], form: j.form, metres: near, first, said };
  rows.push(row);
  if (first !== 'out-of-reach') { await settle(s); return row; }
  const stand = a?.receipt?.answers?.at(-1)?.stand ?? a?.receipt?.stand ?? null, at = stand && told(j.id);
  row.place = !!stand; row.clientTry = scrub(a?.try?.act ?? a?.try?.command ?? a?.receipt?.try?.act ?? '');
  if (!stand) row.why = why(j.id);
  if (!stand || !at) { await settle(s); return row; }
  row.sameFloor = at.sameFloor; row.height = at.height;
  row.ground = at.ground; row.gap = at.gap; row.reach = at.reach;
  const w = await finish(s, await s.cli('act', `walk:${at.x.toFixed(3)},${at.z.toFixed(3)}`, 'gait=run', '--wait'));
  row.walk = codeOf(w); if (row.walk !== 'done') row.walkSaid = scrub(w?.detail ?? '').slice(0, 200);
  const b = await ask(); row.then = codeOf(b); row.thenSaid = scrub(b?.detail ?? b?.receipt?.answers?.at(-1)?.detail).slice(0, 170);
  await settle(s); return row;
}
await run({ dir, seats: 6, instead: async ({ seats, log }) => {
  const entries = entriesIn(seats[0].folder), here = new Set((await catalog(seats[0])).map((k) => k.kind));
  for (const [kind, e] of entries) {
    if (!here.has(kind) || /humanoid/.test(kind)) continue;
    const forms = Object.entries(e.forms ?? {}).filter(([, f]) => f.starts === 'act' && Object.values(f.takes ?? {}).some((t) => t.type === 'thing' && t.select && t.select.in !== 'held')).map(([f]) => f).slice(0, 3);
    if (!forms.length) continue;
    const found = ((await seats[0].cli('find', kind.replace(/^.*:/, '').replace(/_/g, ' '), '--limit', '30')).found ?? []).filter((r) => r.kind === kind && r.id).slice(0, EACH);
    for (const r of found) for (const form of forms) jobs.push({ kind, id: r.id, form });
  }
  for (let i = jobs.length - 1; i > 0; i--) { const k = Math.floor(rnd() * (i + 1)); [jobs[i], jobs[k]] = [jobs[k], jobs[i]]; }
  log(`${jobs.length} asks over ${new Set(jobs.map((j) => j.kind)).size} kinds`);
  await Promise.all(seats.map(async (s) => { for (let j; Date.now() < until && (j = jobs.shift());) { try { console.log('ROW', JSON.stringify(await one(s, j))); } catch (e) { console.log('ROW-ERROR', j.kind, j.form, scrub(e?.message).slice(0, 200)); } } }));
  return { rows };
} });
const far = rows.filter((r) => r.first === 'out-of-reach'), told_ = far.filter((r) => r.place), count = (xs, f) => { const o = {}; for (const x of xs) { const k = f(x); o[k] = (o[k] ?? 0) + 1; } return o; };
console.log('ASKED', rows.length, 'left', jobs.length, 'FIRST', JSON.stringify(count(rows, (r) => r.first)));
console.log('OUT-OF-REACH', far.length, 'kinds', new Set(far.map((r) => r.kind)).size, 'with a place', told_.length, 'on the open ground', told_.filter((r) => r.ground).length, 'on the floor the asker was on', told_.filter((r) => r.sameFloor).length);
console.log('WHY NONE', JSON.stringify(count(far.filter((r) => !r.place), (r) => r.why)), 'BY KIND', JSON.stringify(count(far, (r) => `${r.kind} ${r.form} ${r.place ? 'place' : 'none'}`)));
console.log('WALK', JSON.stringify(count(told_, (r) => r.walk)), 'THEN', JSON.stringify(count(told_, (r) => r.then)));
for (const r of told_.filter((x) => x.walk !== 'done' || x.then === 'out-of-reach')) console.log('LEADS NOWHERE', JSON.stringify(r));
for (const r of far.filter((x) => !x.place)) console.log('NO PLACE', JSON.stringify(r));
