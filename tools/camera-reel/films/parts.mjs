// camera-reel/films/parts.mjs: a film made in two takes or more, where one take has not the time for all of it (#10944).
//
// film.mjs --until <s> stops a film early. The next take (--after <that film>) runs the same minutes from the beginning
// again, keeps no picture until the last cut before the stop, and films on from there. The two meet at a cut, so nothing
// that is not the same in two takes (smoke, leaves) is seen to jump, and what both filmed after it shows whether they are
// one film: the same moments, the same camera. If not, there is no film.
import { spawnSync } from 'node:child_process';
import { existsSync, readFileSync, renameSync, rmSync, writeFileSync } from 'node:fs';

const SAME = { recording: (r) => r.recording?.stream, page: (r) => r.build?.page, query: (r) => r.query, seed: (r) => r.seed, from_us: (r) => r.from_us, to: (r) => r.to, lead: (r) => r.lead, eye: (r) => r.eye, at: (r) => r.at, hour: (r) => r.hour, weather: (r) => r.weather, size: (r) => r.size, fps: (r) => r.fps, gl: (r) => r.gl, browser: (r) => r.browser };
/** How far the camera may stand from itself in two takes, m: its records are kept to the centimetre. */
const NEAR_M = 0.011;

/** The film so far: its settings, its list of shots, and of every picture the moment and the camera. */
export function soFar(file) {
  const json = (kind) => { if (!existsSync(`${file}.${kind}.json`)) throw Error(`${file}.${kind}.json is missing`); return JSON.parse(readFileSync(`${file}.${kind}.json`, 'utf8')); };
  return { file, run: json('run'), list: json('list'), track: json('track') };
}
/** The picture at which the next take goes on: the last cut of the film so far, or its end when it has none. */
export function goesOnAt({ list, track }, fps) {
  const cut = list.cuts.at(-1);
  return cut === undefined ? track.length : Math.min(track.length, Math.round(cut * fps));
}
/** Why the next take is not the same film, `[]` when it is. `track`: its pictures from picture `at` on. */
export function apart(before, { run, list, track, at }) {
  const out = Object.entries(SAME).filter(([, of]) => (of(before.run) ?? null) !== (of(run) ?? null)).map(([k, of]) => `${k} ${of(before.run)} and ${of(run)}`);
  const shots = (l) => JSON.stringify(l.shots.filter((s) => s.t0 < at / run.fps - .05).map((s) => [s.t0, s.key, s.of, s.cut]));
  if (shots(before.list) !== shots(list)) out.push('other shots before the two meet');
  const both = before.track.slice(at);
  const i = both.findIndex((p, k) => { const q = track[k]; return q && (p[0] !== q[0] || p.slice(1).some((v, j) => !(Math.abs(v - q[j + 1]) <= NEAR_M))); });
  if (i >= 0) out.push(`picture ${at + i} differs: ${JSON.stringify(both[i])} and ${JSON.stringify(track[i])}`);
  return out;
}
/** The first `at` pictures of `first`, then all of `then`, as one file `out`. No picture is encoded again. */
export function join2(first, at, then, out) {
  const head = `${out}.head.mp4`, names = `${out}.parts.txt`, whole = `${out}.whole.mp4`;
  const ff = (...a) => { const p = spawnSync('ffmpeg', ['-y', '-loglevel', 'error', ...a], { encoding: 'utf8', timeout: 300_000 }); if (p.status !== 0) throw Error(`ffmpeg: ${(p.stderr || String(p.error)).slice(-300)}`); };
  try {
    // (film.mjs encodes without pictures that need later ones, so the first `at` packets are the first `at` pictures)
    ff('-i', first, '-map', '0:v:0', '-c', 'copy', '-frames:v', String(at), head);
    writeFileSync(names, [head, then].map((f) => `file '${f.replaceAll("'", "'\\''")}'\n`).join(''));
    ff('-f', 'concat', '-safe', '0', '-i', names, '-map', '0:v:0', '-c', 'copy', '-map_metadata', '-1', '-movflags', '+faststart', whole);
    renameSync(whole, out);
  } finally { for (const f of [head, names, whole]) rmSync(f, { force: true }); }
}
