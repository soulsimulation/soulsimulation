// Trial, never merged (#11263): a small and a tall Soul greet each other in a running world, filmed from the world's own history
// on the page as it was and as it is. node own-greet.mjs <scene,…>   (in a built checkout; pages/<name>.html: the index of each build)
import { readFileSync, mkdirSync, writeFileSync, copyFileSync } from 'node:fs';
import { execFile } from 'node:child_process';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { setTimeout as sleep } from 'node:timers/promises';
const root = process.cwd(), use = (f) => import(pathToFileURL(join(root, f)).href);
const { startOldPage } = await use('tools/playtest/arena/new-engine/old-page.mjs');
const { pairSeat, seatClient, seatEnv, pairArgs, lastJson } = await use('tools/playtest/arena/new-engine/seat.mjs');
const { capture } = await use('tools/launch-video/capture.mjs');
const { historyCovering, rangeShot } = await use('tools/launch-video/scene.mjs');
const which = process.argv[2].split(','), pages = (process.env.PAGES ?? 'before,after').split(','), out = resolve('films'), dir = resolve('.local/greet-world');
mkdirSync(out, { recursive: true }); mkdirSync(dir, { recursive: true });
const t0 = Date.now(), lines = [];
const say = (note, facts = {}) => { const l = JSON.stringify({ at: +((Date.now() - t0) / 1000).toFixed(1), note, ...facts }); lines.push(l); console.log(l); writeFileSync(join(out, 'steps.jsonl'), lines.join('\n') + '\n'); };
const code = (a) => (a?.ok === true ? 'ok' : `${a?.code ?? a?.receipt?.reason ?? a?.reason ?? 'no'}: ${String(a?.detail ?? a?.message ?? a?.say ?? a?.raw ?? '').slice(0, 260)}`);
let bad = 0;
/** what is offered, how long it is watched from the yes, s, and whether it goes on until one leaves */
const SCENES = { handshake: { word: 'handshake', s: 9 }, high_five: { word: 'high_five', s: 7 }, fist_bump: { word: 'fist_bump', s: 7 }, hug: { word: 'hug', s: 9 }, hold_hands: { word: 'hold_hands', s: 9, leave: true },
  // (they stand as the last greeting left them, so that no walk comes between the wave and what follows)
  wave_handshake: { word: 'handshake', s: 7, wave: true, pages: ['after', 'next'] }, wave_hug: { word: 'hug', s: 8, wave: true, pages: ['after', 'next'] } };
const AT = [5, 27];
/** The world's creator: paired as an agent of the creator's is, each command answered in JSON. */
async function creatorOf(world, worldDir) {
  const client = await seatClient(), folder = join(dir, 'seats/creator'), home = join(folder, '.souls'), env = seatEnv(home, process.env.V2_REPLICA_PKG ?? process.env.SOULS_REPLICA_PKG);
  mkdirSync(folder, { recursive: true });
  let text = '', asked;
  const done = new Promise((ok, no) => { const c = execFile(process.execPath, [client.pair, ...pairArgs(world, 'creator'), '--creator', `creator-${readFileSync(join(worldDir, 'creator'), 'utf8').trim()}`], { cwd: folder, env, timeout: 60_000, maxBuffer: 4 << 20 }, (e, o, er) => (e ? no(Error(`${o.slice(-300)} ${er.slice(-300)}`)) : ok(lastJson(o))));
    c.stdout.on('data', (d) => { text += d; asked ??= text.split('\n').map(lastJson).find((r) => r?.step === 'approve'); }); });
  done.catch(() => {});
  for (const end = Date.now() + 30_000; !asked && Date.now() < end;) await sleep(50);
  const yes = await fetch(new URL('/v1/pair/approve', world.directory), { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ code: asked?.code, confirm: true, test_person: 'Ada' }) });
  if (yes.status !== 200) throw Error(`the creator's approval answered ${yes.status}`);
  const made = await done; if (made?.ok !== true) throw Error(`the creator is not paired: ${JSON.stringify(made).slice(0, 300)}`);
  return (...words) => new Promise((ok) => execFile(process.execPath, [client.god, ...words], { cwd: folder, env, timeout: 90_000, maxBuffer: 16 << 20 }, (e, o, er) => ok(lastJson(o) ?? { ok: false, raw: `${o.slice(-300)} ${er.slice(-300)}` })));
}
let page; const seats = [], films = [];
try {
  const t = JSON.parse(readFileSync('worlds/templates/mars-camp.json', 'utf8')); delete t.hidden; const template = join(dir, 'template.json'); writeFileSync(template, JSON.stringify(t));
  page = await startOldPage({ template, dir: join(dir, 'world'), pinnedArtifacts: true, timeoutMs: 400_000, log: (m) => console.log(String(m).replace(/https?:\S+/g, '<page>')) });
  say('the world and its page run');
  const god = await creatorOf(page.world, join(dir, 'world/world'));
  for (const [i, name] of ['Ada', 'Bo'].entries()) {
    const s = await pairSeat({ world: page.world, dir: join(dir, 'seats'), label: name.toLowerCase(), name }); seats.push(s);
    const j = await s.join(); if (!j.body) throw Error(`${name} has no body: ${JSON.stringify(j.answer).slice(0, 400)}`); s.body = j.body;
    const lf = join(dir, `look-${i}.json`); writeFileSync(lf, JSON.stringify({ preset: ['woman', 'casual'][i], height: [1.55, 1.95][i] }));
    say(`${name} is in`, { look: code(await s.cli('look', 'set', lf)), height_m: [1.55, 1.95][i] });
  }
  const where = async () => { const p = []; for (const s of seats) p.push((await god('describe', s.body))?.at ?? null); return p; };
  say('what the world serves', { words: JSON.stringify(await seats[0].cli('together', 'kinds')).slice(0, 1500) });
  for (const name of which) { const scene = SCENES[name]; try {
    const walks = scene.wave ? [] : await Promise.all([[-0.9, 0], [0.9, 0]].map(([x, z], i) => seats[i].cli('walk', `${AT[0] + x},${AT[1] + z}`, '--wait'))); say(`${name}: they stand near each other`, { answers: walks.map(code) });
    const offer = await seats[0].cli('together', 'offer', scene.word, 'Bo'); say(`${name}: Ada offers it`, { answer: code(offer) }); await sleep(1200);
    const start = Date.now(); if (scene.wave) { say(`${name}: both wave`, { answers: (await Promise.all(seats.map((s) => s.cli('act', 'wave')))).map(code) }); await sleep(250); }
    const from = Date.now(), yes = await seats[1].cli('together', 'accept', scene.word); say(`${name}: Bo accepts`, { answer: code(yes) }); if (yes?.ok !== true) throw Error('not accepted');
    let near = null, seen = ''; while (Date.now() - from < scene.s * 1000) { const p = await where(), d = p[0] && p[1] ? Math.hypot(p[0][0] - p[1][0], p[0].at(-1) - p[1].at(-1)) : null, now = d === null ? '?' : d.toFixed(2); if (now !== seen) say(`${name}: apart`, { m: now, s: (Date.now() - from) / 1000, p }); seen = now; if (d !== null && (!near || d < near.d - .01)) near = { d, p }; await sleep(250); }
    if (scene.leave) { say(`${name}: Ada leaves`, { answer: code(await seats[0].cli('together', 'leave', scene.word)) }); await sleep(2500); }
    const to = Date.now(); films.push({ name, near, pages: scene.pages, fromUs: start * 1000, toUs: to * 1000 }); say(`${name}: played`, { seconds: (to - from) / 1000, near });
  } catch (e) { bad = 1; say(`${name}: stopped`, { why: String(e.message).slice(0, 300) }); } }
  for (const f of films) for (const which of f.pages ?? pages) { try {
    copyFileSync(join('pages', `${which}.html`), 'apps/web/dist/index.html');
    await historyCovering({ history: join(dir, 'world/world/world/history'), fromUs: f.fromUs, toUs: f.toUs });
    const [a, b] = f.near.p, mid = [(a[0] + b[0]) / 2, (a[1] + b[1]) / 2, (a.at(-1) + b.at(-1)) / 2], along = [b[0] - a[0], b.at(-1) - a.at(-1)], l = Math.hypot(...along) || 1, side = [-along[1] / l, along[0] / l], near = 2.7;
    const shot = rangeShot({ fixed: { position: [mid[0] + side[0] * near + along[0] / l * .5, mid[1] + 1.55, mid[2] + side[1] * near + along[1] / l * .5], target: [mid[0], mid[1] + 1.12, mid[2]], fov: 40 } }, { fromUs: f.fromUs, toUs: f.toUs, aspect: 1 });
    const clip = await capture({ url: page.page, out: join(out, `${f.name}-${which}.mp4`), size: '960x960', fps: 30, hour: '15:30', preset: 'veryfast', step: true, shot, log: (m) => say(`film ${f.name} ${which}`, { note: String(m).replace(/https?:\S+/g, '<page>').slice(0, 300) }) });
    say(`${f.name} ${which}: filmed`, { seconds: clip.seconds, frames: clip.pacing?.frames, errors: (clip.pageErrors ?? []).slice(0, 3).map((x) => String(x).slice(0, 200)) });
  } catch (e) { bad = 1; say(`${f.name} ${which}: not filmed`, { why: String(e.stack ?? e).replaceAll(root, '').replace(/https?:\S+/g, '<page>').slice(0, 700) }); } }
} catch (e) { bad = 1; say('failed', { why: String(e.stack ?? e).replaceAll(root, '').replace(/https?:\S+/g, '<page>').slice(0, 1200) }); }
finally { for (const s of seats) await s.stop().catch(() => {}); await page?.stop().catch(() => {}); }
say(bad ? 'red' : 'green'); process.exit(bad);
