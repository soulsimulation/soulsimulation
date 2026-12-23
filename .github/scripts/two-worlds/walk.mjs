// Trial, never merged (#10112): one owner's two worlds, each on a stand of its own (its own engine, gateway and tokens
// file), paired from one home; the first world's process is quit and started again. Fake minds, no Soul.
import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, readdirSync, rmSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { setTimeout as sleep } from 'node:timers/promises';
const here = p => import(pathToFileURL(resolve(p)).href);
const { startOldPage } = await here('tools/playtest/arena/new-engine/old-page.mjs');
const { newWorld, testOwner } = await here('tools/playtest/rack-bay/staged.mjs');
const dir = resolve('.local/two-worlds'); rmSync(dir, { recursive: true, force: true }); mkdirSync(dir, { recursive: true });
let hide = []; const clean = x => hide.reduce((s, h) => s.replaceAll(h, '<world>'), String(x)).replace(/(creator-[0-9a-f]{32}-\d+)\.[0-9a-f]{64}/g, '$1.<token>');
const t0 = Date.now(), say = (...x) => console.log(clean(`[${((Date.now() - t0) / 1000).toFixed(1)}] ${x.join(' ')}`));
/** One god command of `client` in `home`; a code it prints is approved by `owner`, as the page's card does. */
function god(client, home, owner, words) {
  const env = { PATH: process.env.PATH, HOME: join(dir, 'person'), SOULS_HOME: home, SOULS_REPLICA_PKG: process.env.SOULS_REPLICA_PKG, BRAIN_MODE: 'fake' };
  mkdirSync(env.HOME, { recursive: true });
  const p = spawn(process.execPath, [resolve(client, 'src/creator/souls-god.mjs'), ...words], { cwd: env.HOME, env, stdio: ['ignore', 'pipe', 'pipe'] });
  let o = '', e = '', approved = null; const t = Date.now(), kill = setTimeout(() => p.kill('SIGKILL'), 120_000);
  const read = () => { const m = !approved && /(?:shows the code |"code":")([A-Z0-9]{3,}(?:-[A-Z0-9]+)+)/.exec(o + e); if (m) approved = owner.post('/v1/pair/approve', { code: m[1], confirm: true }).then(r => r.status); };
  p.stdout.on('data', d => { o += d; read(); }); p.stderr.on('data', d => { e += d; read(); });
  return new Promise(done => p.on('close', async code => {
    clearTimeout(kill); let j = {}; for (const l of o.split('\n')) try { j = JSON.parse(l); } catch { /* no line of JSON */ }
    const { ok, step, world, connected, pid, soul, gap, code: why, detail, choices, fix } = j;
    say(`$ god ${words.join(' ')}\n   ${((Date.now() - t) / 1000).toFixed(1)} s, exit ${code}${approved ? `, approve ${await approved}` : ''}: ${JSON.stringify({ ok, step, world, connected, pid, soul, gap, code: why, detail, choices, fix, say: j.say })}${o ? '' : e.slice(-400)}`);
    done(j);
  }));
}
/** The status, asked until it says connected or 30 s have passed. */
async function settled(client, home, owner, words) {
  let s; for (const end = Date.now() + 30_000; ;) { s = await god(client, home, owner, ['status', ...words]); if (s.connected || Date.now() > end) return s; await sleep(6000); }
}
function logs(home) {
  for (const id of existsSync(join(home, 'souls')) ? readdirSync(join(home, 'souls')) : []) {
    const f = join(home, 'souls', id, 'runtime/daemon.log'); if (!existsSync(f)) continue;
    say(`log of ${id}:\n   ${readFileSync(f, 'utf8').trim().split('\n').slice(-8).map(l => l.slice(0, 260)).join('\n   ')}`);
  }
}
const stacks = [], seen = {};
try {
  for (const [d, port] of [['a', 7400], ['b', 8200]]) stacks.push(await startOldPage({ template: 'worlds/templates/empty/genesis.json', dir: join(dir, d), port, create: true, history: false, pinnedArtifacts: true, timeoutMs: 400_000 }));
  const [a, b] = stacks; hide = stacks.flatMap(s => [s.base, new URL(s.base).host]).concat(process.cwd());
  const A = testOwner(a.base), B = testOwner(b.base);
  const grant = async o => (await o.owned() ?? []).map(x => x.grant).find(g => /^creator-[0-9a-f]{32}-\d+$/.test(g ?? ''));
  const first = await newWorld(A, { name: 'First', template: 'genesis' }), second = await newWorld(B, { name: 'Second', template: 'genesis' });
  const gA = await grant(A), gB = await grant(B); say(`worlds ${first} and ${second}, each on its own stand; one creator in both: ${gA === gB} (${gA})`);
  const urlOf = (s, w) => new URL(`/w/${w}/`, s.base).href;
  for (const [arm, client] of [['client 0.6.37', process.argv[2]], ['soul#606', process.argv[3]]]) {
    const is606 = arm === 'soul#606', home = join(dir, is606 ? 'home-606' : 'home-0637', '.souls'), at = w => is606 ? ['--world', w] : [];
    say(`\n===== ${arm}`);
    await god(client, home, A, ['pair', urlOf(a, first), '--creator', gA, '--wait']);
    const p1 = await settled(client, home, A, []);
    await god(client, home, B, ['pair', urlOf(b, second), '--creator', gB, '--wait']);
    if (is606) await god(client, home, A, ['status']); // refused, with the words that choose
    const s1 = await settled(client, home, A, at(first)), s2 = await settled(client, home, B, at(second));
    say(`the first world's process after the second pairing: ${s1.pid === p1.pid ? 'the same one' : 'another one'}`);
    await god(client, home, A, ['quit', ...at(first)]);
    const r1 = await settled(client, home, A, at(first)), r2 = await settled(client, home, B, at(second));
    logs(home);
    seen[arm] = { first: s1.world, firstConnected: s1.connected, second: s2.world, secondConnected: s2.connected, sameProcess: s1.pid === p1.pid, firstAgain: r1.connected, firstGap: r1.gap ?? null, secondStill: r2.connected };
    if (is606) {
      say('\n===== soul#606, and a third world on the FIRST world\'s stand: one engine, one gateway, one tokens file under two names');
      const third = await newWorld(A, { name: 'Third', template: 'genesis' });
      await god(client, home, A, ['pair', urlOf(a, third), '--creator', gA, '--wait']);
      await god(client, home, A, ['quit', '--world', first]);
      const s = await settled(client, home, A, ['--world', first]); logs(home);
      seen['one stand, two names'] = { firstAgain: s.connected, firstGap: s.gap ?? null };
      await god(client, home, A, ['quit', '--world', third]);
    }
    for (const w of is606 ? [first, second] : [null]) await god(client, home, A, ['quit', ...(w ? at(w) : [])]);
  }
} catch (e) { say(`FAILED ${e.stack?.split('\n').slice(0, 5).join(' | ')}`); process.exitCode = 1; }
finally { for (const s of stacks) await s.stop().catch(() => {}); }
for (const [k, v] of Object.entries(seen)) say(`RESULT ${k}: ${JSON.stringify(v)}`);
process.exit();
