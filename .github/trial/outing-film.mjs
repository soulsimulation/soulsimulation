// TRIAL, never merged (#4932): pieces of an outing (outing.mjs), filmed on the page from the recorded world's own history, each
// piece uncut and at real speed. The page runs on COPY/page/world, a copy of the record's world, so the record itself is never written to.
//   REC (outing.mjs's OUT), PIECES (a JSON file of [{name, from, to (world µs), path (the shot's own points) | nothing, track ('car.jsonl') | null, camera: {back, up, side, ahead, fov} | {eye, at, fov}}]), WHICH (names)
import { mkdirSync, readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { startOldPage } from '../../tools/playtest/arena/new-engine/old-page.mjs';
import { capture } from '../../tools/launch-video/capture.mjs';
import { historyCovering, rangeShot, worldOf } from '../../tools/launch-video/scene.mjs';
import { placesIn } from '../../tools/launch-video/v2-history.mjs';

const REC = resolve(process.env.REC), dir = resolve(process.env.COPY), FILMS = resolve(process.env.LOOKS_OUT); mkdirSync(FILMS, { recursive: true });
const t0 = Date.now(), say = (what, facts = {}) => console.log(JSON.stringify({ at: +((Date.now() - t0) / 1000).toFixed(1), what, ...facts }));
const which = (process.env.WHICH ?? '').split(',').filter(Boolean), pieces = JSON.parse(readFileSync(process.env.PIECES, 'utf8')).filter((p) => !which.length || which.includes(p.name));
/** car.jsonl's rows, taken every 100 ms or so, → one every 50 ms, between the two around it. */
const evenly = (l) => { const out = []; for (let t = l[0][0], i = 0; t <= l.at(-1)[0]; t += 50_000) { while (i + 2 < l.length && l[i + 1][0] <= t) i++; const [a, b] = [l[i], l[i + 1]], u = Math.max(0, Math.min(1, (t - a[0]) / (b[0] - a[0] || 1))), turn = Math.atan2(Math.sin(b[3] - a[3]), Math.cos(b[3] - a[3])); out.push([t, a[1] + (b[1] - a[1]) * u, a[2] + (b[2] - a[2]) * u, a[3] + turn * u, a[4] + (b[4] - a[4]) * u]); } return out; };
let page, bad = 0;
try {
  // the very facts it was made from (outing.mjs's made.json)
  const made = JSON.parse(readFileSync(join(REC, 'made.json'), 'utf8')); if (made.template === 'template.json') made.template = join(REC, 'template.json');
  const { add, facts } = worldOf(made, dir);
  page = await startOldPage({ template: made.template, add, facts, dir: join(dir, 'page'), pkg: process.env.V2_REPLICA_PKG, bin: process.env.V2_BIN, timeoutMs: 400_000, log: (s) => say('page', { note: String(s).replace(/https?:\S+/g, '<page>').slice(0, 160) }) });
  say('the recorded world and its page run');
  for (const p of pieces) {
    const rows = p.track ? evenly(readFileSync(join(REC, p.track), 'utf8').split('\n').filter(Boolean).map((l) => JSON.parse(l))) : null, c = p.camera ?? {}, T = (p.to - p.from) / 1e6;
    // the place between the two rows around t: the nearer row alone would let the camera's path fall behind and catch up again
    const where = (t) => { const k = Math.max(0, Math.min(rows.length - 1.001, (t - rows[0][0]) / 50_000)), i = Math.floor(k), u = k - i, a = rows[i], b = rows[i + 1]; return a.map((v, j) => v + (b[j] - v) * u); };
    // the car's place and heading, evened over 1.2 s to each side, so that the camera never jerks
    const even = (t, s = 12) => { let x = 0, y = 0, z = 0, a = 0, b = 0, n = 0; for (let d = -s; d <= s; d++) { const r = where(t + d * 1e5); x += r[1]; z += r[2]; a += Math.sin(r[3]); b += Math.cos(r[3]); y += r[4] ?? 0; n++; } return { x: x / n, y: y / n, z: z / n, yaw: Math.atan2(a, b) }; };
    const path = p.path ?? []; if (!p.path) for (let at = -0.5; at <= T + 0.8; at += 0.25) /* past both ends: a path starts and ends at rest */ {
      if (c.eye) { path.push({ at, position: c.eye, target: c.at, fov: c.fov ?? 45 }); continue; }
      const q = even(p.from + at * 1e6, c.even ?? 14), h = even(p.from + at * 1e6, 25).yaw, f = [Math.sin(h), Math.cos(h)], r = [-f[1], f[0]];
      path.push({ at, position: [q.x - f[0] * c.back + r[0] * (c.side ?? 0), q.y + c.up, q.z - f[1] * c.back + r[1] * (c.side ?? 0)], target: [q.x + f[0] * (c.ahead ?? 4), q.y + 1, q.z + f[1] * (c.ahead ?? 4)], fov: c.fov ?? 46 });
    }
    await historyCovering({ history: join(dir, 'page/world/world/history'), fromUs: p.from, toUs: p.to, read: (a) => placesIn({ ...a, pkg: process.env.V2_REPLICA_PKG }) });
    const size = (process.env.SIZE ?? '1280x720').split('x').map(Number), shot = rangeShot({ path, smooth: true }, { fromUs: p.from, toUs: p.to, aspect: size[0] / size[1] });
    const clip = await capture({ url: page.page, out: join(FILMS, `${p.name}.mp4`), size: size.join('x'), fps: 60, hour: p.hour ?? '15:00', preset: 'veryfast', step: true, shot, log: (s) => say('film', { note: String(s).replace(/https?:\S+/g, '<page>').slice(0, 200) }) });
    say('filmed', { name: p.name, seconds: clip.seconds, frames: clip.pacing?.frames, black: clip.blackFrames?.black ?? null, pageErrors: clip.pageErrors?.length });
  }
} catch (e) { bad = 1; say('failed', { why: String(e.stack ?? e).replaceAll(process.cwd(), '').replace(/https?:\S+/g, '<page>').slice(0, 1500) }); }
finally { await page?.stop().catch(() => {}); }
process.exit(bad);
