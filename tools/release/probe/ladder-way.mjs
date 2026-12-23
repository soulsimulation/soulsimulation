// Trial only (#8061), never for main: a Soul on a fresh Eden is told to climb the barn's ladder; where it is each
// few seconds and how its climb ends. Run inside a checkout of the release it tries:
//   node ladder-way.mjs --checkout <dir> --dir <fresh> [--plans <folder> [--only <area,...>]] [--again-bin <dir> --again-pkg <dir>]
//     [--template <file named eden-2026.json>] [--arrival <place>]
import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const opt = (k) => { const i = process.argv.indexOf(`--${k}`); return i > 0 ? process.argv[i + 1] : null; };
const checkout = resolve(opt('checkout')), dir = resolve(opt('dir'));
const from = (p) => import(pathToFileURL(join(checkout, p)).href);
// the creator's client reads the library the released programs came with (seat.mjs REPLICA_PKG)
process.env.SOULS_REPLICA_PKG ??= process.env.V2_REPLICA_PKG;
const { startWorld, stopWorld } = await from('tools/playtest/arena/new-engine/world.mjs');
const { front, pairSeat } = await from('tools/client-eval/every-act.mjs');
const { served } = await from('v2/client/pin.mjs');
const LOOK = { height: 1.9, hair: 'bob', hair1: 'auburn', facialHair: 'beard', glasses: 'round', top: 'jacket' };
const say = (...x) => console.log(...x.map((v) => (typeof v === 'string' ? v : JSON.stringify(v))));
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
mkdirSync(dir, { recursive: true });
const web = join(dir, 'web');
mkdirSync(web, { recursive: true });
writeFileSync(join(web, 'index.html'), '<!doctype html><title>no page</title>');

const short = (x) => String(JSON.stringify(x)).slice(0, 700);
/** The act's end: its receipt read every 2 s, with the Soul's place, until the world ends it or `ms` is over. */
async function follow(seat, sent, ms) {
  const t0 = Date.now();
  let said = '', told = t0;
  for (;;) {
    const r = await seat.cli('receipt', String(sent.sequence));
    const answers = r?.receipt?.answers ?? r?.answers ?? [];
    const line = short(answers.map((a) => [a.answer, a.reason, a.detail, a.at]));
    if (line !== said) { say(`  ${((Date.now() - t0) / 1000).toFixed(1)} s receipt`, line); said = line; }
    const end = answers.find((a) => a.answer === 'refused') ?? answers.find((a) => a.answer === 'receipt');
    if (Date.now() - told > 10_000) { told = Date.now(); await where(seat, `at ${Math.round((Date.now() - t0) / 1000)} s`); }
    if (end || Date.now() - t0 > ms) { say('  whole receipt', JSON.stringify(r).slice(0, 2500)); return end ?? null; }
    await wait(2000);
  }
}
async function where(seat, what) {
  const l = await seat.cli('look');
  say(`  ${what}:`, short({ room: l.room, at: l.at_m ?? l.position ?? l.me?.at, doing: l.doing, in: l.in, ok: l.ok }));
  return l;
}

const clientDir = join(dir, 'client');
await served({ out: clientDir });
const env = { V2_WEB: web };
const noReach = (w) => { try { return JSON.parse(readFileSync(join(w.dir, 'world', 'no-reach.json'), 'utf8')); } catch { return null; } };
let nodes = [];
/** Every plan of `--plans <folder of plans>` applied by the world's creator, in folder order; `--only a,b` those areas. */
async function plans(world) {
  const { pairCreator } = await from('tools/playtest/rack-bay/rack-bay.mjs');
  const { applyPlan, plansIn } = await from('tools/playtest/eden-showcase/showcase.mjs');
  const only = opt('only')?.split(',') ?? null;
  const god = await pairCreator({ world, worldDir: world.dir, dir });
  try {
    let d = null;
    for (let i = 0; i < 240 && !((d = await god('describe')).nodes ?? []).length; i++) await wait(500);
    if (!(d?.nodes ?? []).length) throw Error(`the creator has no copy of the world: ${short(d)}`);
    let applied = 0;
    for (const p of plansIn(resolve(opt('plans')))) {
      if (only && !only.includes(p.area)) continue;
      const a = await applyPlan(god, p.file);
      applied += a.ok ? 1 : 0;
      say(`  plan ${p.folder}: ${a.ok ? 'applied' : 'NOT ALL APPLIED'}`, short(a.counts ?? a.code ?? null));
    }
    if (!applied) throw Error('no plan was applied');
    nodes = (await god('describe')).nodes ?? [];
    const barn = nodes.find((n) => n.name === 'eden-barn-1' || /barn/i.test(n.name ?? ''));
    say('  barn-ladder is', short(nodes.find((n) => n.name === 'barn-ladder') ?? 'not named so'), 'the barn', short(barn));
  } finally { await god.quit(); }
}
async function trial(label, extra, cases, first = null) {
  const start = () => startWorld({ template: opt('template') ? resolve(opt('template')) : 'worlds/templates/eden-2026.json', dir: join(dir, 'world'), env: { ...env, ...extra } });
  let world = await start();
  const place = opt('arrival');
  if (place && !JSON.parse(readFileSync(join(world.dir, 'world/world.json'), 'utf8')).arrival) {
    await stopWorld(world);
    say(execFileSync(join(extra.V2_BIN ?? process.env.V2_BIN, 'worldd'), ['arrival', '--dir', join(world.dir, 'world'), '--place', place], { encoding: 'utf8' }).trim());
    world = await start();
  }
  say(`== ${label}: world up in ${Math.round(world.bootMs / 1000)} s`);
  if (first) await first(world);
  const shut = noReach(world);
  if (shut) say('  the start judged', (shut.uses ?? []).length, 'uses out of reach; of the ladder:', short((shut.uses ?? []).filter((u) => String(u.thing) === String(nodes.find((n) => n.name === 'barn-ladder')?.id))));
  const door = await front(clientDir, world.base);
  const site = `${door.url}/w/${world.world}/`;
  const out = [];
  try {
    for (const [name, c] of cases) {
      say(`-- ${label} / ${c.what}`);
      let seat = null;
      try {
        seat = await pairSeat({ client: join(clientDir, 'soul.mjs'), site, directory: world.directory, dir: join(dir, label), name });
        const s = await seat.cli('status');
        say('  status', short(s));
        await where(seat, 'arrived');
        const dress = async () => {
          const f = join(dir, `${name}.json`);
          writeFileSync(f, JSON.stringify(LOOK));
          say('  look set', short(await seat.cli('look', 'set', f)));
          await wait(3000);
        };
        if (c.look) await dress();
        for (const act of c.first ?? []) {
          const a = await seat.cli('act', act.do);
          say(`  ${act.do}`, short(a));
          if (act.ends && a.ok === true) say('  ended', short(await follow(seat, a, 240_000)));
          else await wait(act.ms ?? 3500);
        }
        if (c.lookThen) await dress();   // tall only once it stands there: a tall body is refused the walk to the fountain
        await where(seat, 'before the climb');
        const t0 = Date.now();
        let a = await seat.cli('act', 'climb:barn-ladder');
        say('  climb:barn-ladder', JSON.stringify(a).slice(0, 1500));
        const end = a.ok === true ? await follow(seat, a, 400_000) : a;
        const l = await where(seat, 'after');
        if (end?.answer !== 'receipt') {
          say('  the whole look where it stopped', JSON.stringify(l).slice(0, 6000));
          for (const act of ['climb:barn-ladder', 'walk:barn-craft-table']) {
            const b = await seat.cli('act', act);
            say(`  again, ${act}`, JSON.stringify(b).slice(0, 1200));
            if (b.ok === true) say('  ended', short(await follow(seat, b, 200_000)));
            await where(seat, `after the second ${act}`);
          }
        }
        const on = (end?.answer === 'receipt') ? 'climbed' : end?.reason ?? end?.code ?? 'no end';
        out.push({ label, case: c.what, on, s: Math.round((Date.now() - t0) / 1000), doing: l.doing });
        // off the ladder and out of the barn, so the next Soul finds both free
        await seat.cli('act', 'rise', '--wait');
        await seat.cli('act', 'walk:windmill');
        await wait(12_000);
      } catch (e) { say('  FAILED', String(e?.stack ?? e).slice(0, 600)); out.push({ label, case: c.what, on: `probe: ${String(e?.message ?? e).slice(0, 120)}` }); }
      await seat?.cli('quit').catch(() => null);
    }
  } finally { door.close(); await stopWorld(world); }
  const log = join(dir, 'world/logs/worldd.log');
  if (existsSync(log)) say('worldd says:', readFileSync(log, 'utf8').split('\n').filter((x) => /no-way|refus|warn|error|sealed|no-place|slot|ladder/i.test(x)).slice(0, 40).join('\n'));
  return out;
}

// the look's own order (tools/release/look.mjs): dressed at 1.9 m, told to walk to the fountain, and the climb sent as
// soon as the page has shown a metre of that walk (2.7 to 4 s on the live world)
const live = (ms) => ({ what: `as the look: 1.9 m, walk:fountain, the climb ${ms} ms later`, look: true, first: [{ do: 'walk:fountain', ms }] });
const plain = { what: 'a plain body, walk:fountain, the climb 3000 ms later', first: [{ do: 'walk:fountain', ms: 3000 }] };
const again = opt('again-bin');
const rows = await trial('fresh', {}, again
  ? [['Lookout', live(3000)]]
  : [['Lookout', live(2700)], ['Lookouta', live(3300)], ['Lookoutb', live(4000)], ['Plain', plain]], opt('plans') ? plans : null);
if (again) rows.push(...await trial('again', { V2_BIN: resolve(again), V2_REPLICA_PKG: resolve(opt('again-pkg')) },
  [['Lookoutc', live(2700)], ['Lookoutd', live(3300)], ['Lookoute', live(4000)], ['Plaine', plain]]));
say('ROWS');
for (const r of rows) say(r);
