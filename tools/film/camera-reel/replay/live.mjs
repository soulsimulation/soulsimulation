// camera-reel/replay/live.mjs: a world of one's own is played, a real page films it, and the box is held against the page on the
// same minutes (page.mjs). The world comes from a module whose `record({ timetable, file, out, minutes, onBegin })` plays a
// timetable with released clients, calls `onBegin({ world, page, fromUs })` once as it begins, and leaves `cast.json`
// ({ from_us, to_us }) and the world's folder with its history in `out`.
//
//   node tools/film/camera-reel/replay/live.mjs --by <module> --timetable <file.json> --out <folder> [--minutes 10] [--query 'director=stories'] [--gpu <device>]
//
// The replica package is the one the environment names (SOULS_REPLICA_PKG, else V2_REPLICA_PKG): the engine's that wrote the history.
import { existsSync, readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';
import { compare, film } from './page.mjs';
import { readRecording, save } from './recording.mjs';

const args = process.argv.slice(2), opt = (k, d) => { const i = args.indexOf('--' + k); return i >= 0 ? args[i + 1] : d; };
const by = opt('by'), file = opt('timetable'), out = resolve(opt('out', '.')), pkg = process.env.SOULS_REPLICA_PKG || process.env.V2_REPLICA_PKG;
if (!by || !file || !opt('out') || !pkg) { console.error('usage: live.mjs --by <module> --timetable <file.json> --out <folder> [--minutes 10] [--query <switches>] [--gpu <device>], with V2_REPLICA_PKG set'); process.exit(2); }
const minutes = Number(opt('minutes', 10)), { record } = await import(pathToFileURL(resolve(by)).href), filmed = join(out, 'film.json');
let failed = null;
await record({ timetable: JSON.parse(readFileSync(file, 'utf8')), file: resolve(file), out, minutes, onBegin: async ({ page, fromUs }) => {
  // (the hook ends by itself, whatever the browser does: the world waits for it)
  const until = fromUs / 1000 + minutes * 60_000, stop = new AbortController(), late = new Promise((_, no) => setTimeout(() => no(new Error('the film did not end in time')), until - Date.now() + 60_000).unref());
  try { await Promise.race([film({ url: page, out: filmed, until, query: opt('query', ''), gpu: opt('gpu'), signal: stop.signal }), late]); } catch (e) { failed = e; } finally { stop.abort(); }
} });
if (failed || !existsSync(filmed)) { console.error('no film:', failed?.stack ?? 'nothing was written'); process.exit(1); }
const cast = JSON.parse(readFileSync(join(out, 'cast.json'), 'utf8')), rec = join(out, 'recording.rec');
save(rec, await readRecording({ history: join(out, 'world/world/history'), fromUs: cast.from_us - 5e6, toUs: cast.to_us, pkg }));
await compare({ film: filmed, rec, out: join(out, 'compare.json') });
process.exit(0);
