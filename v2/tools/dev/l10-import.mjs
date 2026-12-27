// Trial, never merged: each place goes out of its own local world by `god export` and into an empty one by `god import`.
// Everything of the file must stand at its very place, a second import must change nothing, and one undo must empty it.
//   node v2/tools/dev/l10-import.mjs <built client> <first port> <out folder> <template>...
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
const [client, base, out, ...names] = process.argv.slice(2), sleep = (ms) => new Promise((ok) => setTimeout(ok, ms));
mkdirSync(out, { recursive: true });
const last = (r) => { try { return JSON.parse(r.stdout.trim().split('\n').at(-1)); } catch { throw new Error(`no answer: ${r.stdout?.slice(-500)} ${r.stderr?.slice(-500)}`); } };
let nth = 0, wrong = 0;
const running = []; process.on('exit', () => { for (const p of running) if (p.exitCode === null) p.kill('SIGTERM'); });
// Where the Soul of an empty world stands: nothing may be built on it, so it is where a Soul of the place itself arrives.
const AT = { 'l10-littlemartians-two': '0,0' }, AWAY = { 'l10-littlemartians-two': '15,-25' };
async function open(of, at = '95,95') {
  const p = spawn('bash', ['v2/tools/dev/run.sh', '--copy', of, ...(of.endsWith('bare.souls.json') ? ['--at', at] : []), '--port', String(Number(base) + 10 * nth++), '--client', client], { stdio: ['ignore', 'pipe', 'pipe'] });
  running.push(p); let said = ''; for (const s of [p.stdout, p.stderr]) s.on('data', (d) => { said += d; });
  while (!/^end /m.test(said)) { assert.equal(p.exitCode, null, said.slice(-3000)); await sleep(200); }
  const dir = /^soul {2}(\S+)\/soul look/m.exec(said)[1];
  return { soul: (...w) => spawnSync(join(dir, 'soul'), w, { encoding: 'utf8', timeout: 300_000, maxBuffer: 1 << 28 }), god: (...w) => last(spawnSync(join(dir, 'god'), w, { encoding: 'utf8', timeout: 600_000, maxBuffer: 1 << 28 })), end: async () => { p.kill('SIGTERM'); await new Promise((ok) => p.on('close', ok)); } };
}
const plain = (k) => k.split('@')[0];
const all = (w, k) => { const f = join(out, `${k}.json`); rmSync(f, { force: true }); const a = w.god('export', f); assert.ok(a.ok, JSON.stringify(a).slice(0, 800)); return JSON.parse(readFileSync(f, 'utf8')); };
/** Each thing by its kind, where it stands under what it stands on, its turn, its size and its parts. */
const places = (w) => { const by = new Map(w.nodes.map((n) => [n.id, n])), path = (n) => (n?.parent ? `${path(by.get(n.parent))}/${plain(n.kind)}@${n.pose?.at ?? ''}` : ''); return w.nodes.map((n) => [plain(n.kind), JSON.stringify([path(n), n.pose?.orientation?.map(Number), n.fields[11], n.fields[16]])]); };
const looks = (w) => (w.nodes.find((n) => plain(n.kind) === 'eden:ground')?.fields?.[102] ?? []).length, kinds = (w) => w.nodes.filter((n) => plain(n.kind) === 'souls:kind').length;
const must = (what, a, b) => { const good = JSON.stringify(a) === JSON.stringify(b); if (!good) wrong++; console.log(`${good ? 'ok   ' : 'WRONG'} ${what}: ${JSON.stringify(a)}${good ? '' : `, wanted ${JSON.stringify(b)}`}`); };
const FIND = ['chair', 'house', 'hill', 'bowl', 'table'], found = (w) => FIND.map((q) => { const a = w.god('find', q); return [q, a.ok, (a.kinds ?? a.matches ?? a.found ?? []).map((k) => k.kind ?? k)]; });
const bare = join(out, 'bare.souls.json'); if (!existsSync(bare)) { const w = await open('empty'); assert.ok(w.god('export', bare).ok); await w.end(); }
for (const name of names) try {
  const f = join(out, `${name}.souls.json`), from = await open(name); assert.ok(from.god('export', f).ok); await from.end();
  const file = JSON.parse(readFileSync(f, 'utf8')), w = await open(bare, AT[name]), before = w.god('describe').nodes.length, finds = found(w);
  console.log(`\n== ${name}: ${file.nodes.length} things in the file, ${kinds(file)} kinds, ${looks(file)} looks`);
  const dry = w.god('import', f, '--dry'); console.log('dry ', JSON.stringify({ ok: dry.ok, code: dry.code, say: dry.say }));
  must('a dry run changes nothing', w.god('describe').nodes.length, before);
  const some = (a) => JSON.stringify({ ok: a.ok, code: a.code, say: a.say, in_the_way: a.in_the_way, taken_back: a.taken_back, stays: a.stays, fix: a.fix, undo_all: a.undo_all, detail: a.detail }).slice(0, 2500), things = () => w.god('describe').nodes.length;
  if (AWAY[name]) { // whole or not at all: nothing goes in while somebody stands in the garden's middle; they walk off
    const t0 = Date.now(), first = w.god('import', f); console.log(`with somebody in the middle ${((Date.now() - t0) / 1000).toFixed(1)} s`, some(first));
    must('nothing goes in, and what is in the way is named', [first.ok, first.in_the_way?.length > 0, first.placed, things()], [false, true, undefined, before]);
    const went = w.soul('walk', AWAY[name], '--wait'); console.log('walks off', went.status);
  }
  const spoilt = JSON.parse(readFileSync(f, 'utf8')), door = spoilt.nodes.flatMap((n) => n.links ?? []).findLast((l) => l.type === 'eden:doorway');
  if (door) { // the last doorway leads back into the place it leaves, which every world refuses: when all the rest stands
    door.ends = [door.ends[door.owner], door.ends[door.owner]]; const bad = join(out, `${name}-bad.json`); writeFileSync(bad, JSON.stringify(spoilt));
    const t0 = Date.now(), no = w.god('import', bad); console.log(`refused at the very end ${((Date.now() - t0) / 1000).toFixed(1)} s`, some(no));
    must('all of it is taken back', [no.ok, no.taken_back > 0, things(), kinds(all(w, `${name}-back`))], [false, true, before, kinds(JSON.parse(readFileSync(bare, 'utf8')))]);
  }
  const t = Date.now(), a = w.god('import', f); console.log(`real ${((Date.now() - t) / 1000).toFixed(1)} s`, JSON.stringify({ ok: a.ok, code: a.code, detail: a.detail, edits: a.edits, placed: a.placed, no_look: a.no_look, no_room: a.no_room?.length, off_land: a.off_land?.length, say: a.say }));
  must('it went through', a.ok, true); must('as many as the dry run said', a.placed, dry.placed);
  const now = all(w, `${name}-now`), have = new Map(); for (const [, p] of places(now)) have.set(p, (have.get(p) ?? 0) + 1);
  const lack = {}; for (const [k, p] of places(file)) { const n = have.get(p) ?? 0; if (n) have.set(p, n - 1); else lack[k] = (lack[k] ?? 0) + 1; }
  must('things of the file not at their very place', lack, {}); must('looks', looks(now), looks(file));
  const after = found(w); console.log('find', JSON.stringify(finds.map(([q, ok, k]) => [q, ok, k.length]))); must('find answers the same', JSON.stringify(after) === JSON.stringify(finds) && finds.every(([, ok, k]) => ok && k.length > 0), true);
  const again = w.god('import', f), twice = all(w, `${name}-twice`);
  must('a second import', { ok: again.ok, placed: again.placed, things: twice.nodes.length }, { ok: true, placed: 0, things: now.nodes.length });
  { // the same place once more, as another world's: every thing of it is where one of the creator's own stands
    const other = join(out, `${name}-other.json`), moved = JSON.parse(readFileSync(f, 'utf8').replaceAll(file.nodes[0].id.split('-')[0], 'ab'.repeat(16))), g = moved.nodes.find((n) => plain(n.kind) === 'eden:ground').id;
    for (const n of moved.nodes) if (n.parent === g && n.pose) n.pose.at[0] = typeof n.pose.at[0] === 'string' ? String(Number(n.pose.at[0]) + 500_000) : n.pose.at[0] + 500_000;
    writeFileSync(other, JSON.stringify(moved)); console.log('half a metre beside itself', JSON.stringify({ dry: w.god('import', other, '--dry').say }));
    const n0 = things(), t1 = Date.now(), o = w.god('import', other); console.log(`onto itself ${((Date.now() - t1) / 1000).toFixed(1)} s`, JSON.stringify({ placed: o.placed, no_room: o.no_room?.length, more: o.more_no_room }), some(o).slice(0, 700));
    if (o.undo_all) console.log('and back', w.god(...o.undo_all.split(' ').slice(1)).ok); must('what stood before stands', things(), n0); if (things() !== n0) await w.end();
  }
  if (a.undo_all) { const u = w.god(...a.undo_all.split(' ').slice(1)); must('one undo leaves what stood before', { ok: u.ok, things: w.god('describe').nodes.length }, { ok: true, things: before }); } else must('it names its undo', false, true);
  await w.end();
} catch (e) { wrong++; console.log(`WRONG ${name}:`, e.stack?.slice(0, 2500)); }
// A house of the creator's own stands where the village's comes: nothing goes through it, and the answer names what stays away.
try {
  const f = join(out, 'pond-village.souls.json'), file = JSON.parse(readFileSync(f, 'utf8')), w = await open(bare);
  const g = file.nodes.find((n) => plain(n.kind) === 'eden:ground').id, theirs = file.nodes.find((n) => n.parent === g && plain(n.kind) === 'eden:cottage'), [x, , z] = theirs.pose.at.map((v) => Number(v) / 1e6);
  const ground = w.god('describe').nodes.find((n) => plain(n.kind) === 'eden:ground').id, mine = w.god('place', 'eden:cottage', '--in', ground, '--at', `${x + 1},${z + 1}`); console.log(`\n== a cottage of my own at ${x + 1},${z + 1}, then the pond village:`, JSON.stringify(mine).slice(0, 300)); must('my cottage stands', mine.ok, true);
  const own = (k) => { const ns = all(w, k).nodes; return ns.filter((n) => plain(n.kind) === 'eden:cottage').map((n) => n.pose.at.map((v) => Number(v) / 1e6).join()).sort(); }, was = own('mine-before'), a = w.god('import', f);
  console.log(JSON.stringify({ ok: a.ok, code: a.code, detail: a.detail, placed: a.placed, no_room: a.no_room, more_no_room: a.more_no_room, say: a.say }).slice(0, 2500));
  const now = own('mine-after'); must('my cottage is where it was, and theirs did not come', [now.includes(was[0]), now.includes([x, 0, z].join()), now.length], [true, false, 4]);
  await w.end();
} catch (e) { wrong++; console.log('WRONG a house in the way:', e.stack?.slice(0, 2500)); }
console.log(wrong ? `\n${wrong} wrong` : '\nall as it should be');
process.exit(wrong ? 1 : 0);
