// Trial only (#9137, #9298): films the evening a rehearsal kept, from its world's own history, one drawn frame a world tick.
//   node .github/trial/film.mjs gathering|games <run dir> <out dir>
import { mkdirSync, readFileSync, readdirSync, symlinkSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { REPO_ROOT } from '../../tools/lib/paths.mjs';
import { startOldPage } from '../../tools/playtest/arena/new-engine/old-page.mjs';
import { capture } from '../../tools/launch-video/capture.mjs';
import { historyCovering, rangeShot } from '../../tools/launch-video/scene.mjs';

const [kind, runDir, outDir] = [process.argv[2], resolve(process.argv[3]), resolve(process.argv[4])];
const log = (s) => console.error(`film: ${new Date().toISOString().slice(11, 19)} ${s}`);
mkdirSync(outDir, { recursive: true });
let template, facts, src, from, to, camera; const marks = [];
if (kind === 'gathering') {
  const r = JSON.parse(readFileSync(join(runDir, 'rehearsal-private.json'), 'utf8')), c = r.commands;
  template = 'worlds/templates/eden-district.json'; src = join(runDir, 'world');
  facts = join(runDir, 'stage', readdirSync(join(runDir, 'stage')).find((f) => f === 'facts.json') ?? 'facts.json');
  for (const x of c) if (/^C /.test(x.row.phase)) marks.push({ at: x.at - x.row.ms, end: x.at, n: x.row.n, who: x.row.who, words: x.row.words.join(' ').slice(0, 90), outcome: x.row.outcome });
  from = marks[0].at - 2000; to = marks.at(-1).end + 4000;
  const [x, z] = r.room.end.table;
  camera = { fixed: { position: [77.9, 2.5, -8.6], target: [x, 1.15, z], fov: 52 } };
} else {
  const r = JSON.parse(readFileSync(join(runDir, 'run.json'), 'utf8')), id = r.things.cards;
  template = 'worlds/templates/eden-2026.json'; src = join(runDir, 'world/world'); facts = join(runDir, 'eden.facts.json');
  for (const s of readdirSync(join(runDir, 'seats')).filter((f) => f.endsWith('.jsonl'))) {
    const open = new Map();
    for (const l of readFileSync(join(runDir, 'seats', s), 'utf8').trim().split('\n')) {
      const e = JSON.parse(l);
      for (const x of Array.isArray(e.message?.content) ? e.message.content : []) {
        if (x.type === 'tool_use' && x.input.command.includes(id)) open.set(x.id, { at: e.at, who: s.replace('.jsonl', ''), words: x.input.command.replace(/^.*soul\.mjs \S+ /, '').replaceAll(id, 'cards') });
        if (x.type === 'tool_result' && open.has(x.tool_use_id)) marks.push({ ...open.get(x.tool_use_id), end: e.at, ok: !/"ok":false/.test(String(x.content)) });
      }
    }
  }
  marks.sort((a, b) => a.at - b.at);
  const joins = marks.filter((m) => m.words.startsWith('join') && m.ok), piles = marks.filter((m) => m.words.includes('take_the_pile') && m.ok);
  from = Math.min(...joins.map((m) => m.end)) - 12_000; to = (piles[1] ?? marks.at(-1)).end + 6000;
  camera = { fixed: { position: [111.6, 2.9, 9.0], target: [107.0, 1.25, 6.9], fov: 48 } };
}
if (process.env.FILM_SECONDS) to = Math.min(to, from + Number(process.env.FILM_SECONDS) * 1000);
writeFileSync(join(outDir, 'marks.json'), JSON.stringify({ from, to, marks: marks.map((m) => ({ ...m, s: +((m.at - from) / 1000).toFixed(1), ends_s: +((m.end - from) / 1000).toFixed(1) })) }, null, 1));
log(`${((to - from) / 1000).toFixed(1)} s to film`);
const F = join(REPO_ROOT, '.local', `film-${kind}`); mkdirSync(F, { recursive: true }); symlinkSync(src, join(F, 'world'));
const page = await startOldPage({ template, facts, dir: F, timeoutMs: 600_000, shellWaitMs: 400_000, log });
let code = 0;
try {
  const fromUs = from * 1000, toUs = to * 1000;
  await historyCovering({ history: join(src, 'world/history/'), fromUs, toUs, waitS: 180, log });
  const shot = rangeShot(camera, { fromUs, toUs, aspect: 16 / 9 });
  const r = await capture({ url: `${page.page}${page.page.includes('?') ? '&' : '?'}quality=${process.env.FILM_QUALITY ?? 'full'}`, out: join(outDir, `${kind}.mp4`), shot, size: '960x540', fps: 10, hour: '12:00', preset: 'veryfast', step: true, log });
  log(JSON.stringify({ gpu: r.gpu, seconds: r.seconds, size: r.size, black: r.blackFrames, errors: r.pageErrors, pacing: r.pacing }).slice(0, 600));
} catch (e) { code = 1; log(e.stack); }
await page.stop();
process.exit(code);
