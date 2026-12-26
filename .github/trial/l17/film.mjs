// node film.mjs <folder with *.tar of a job>...   each film at its true speed, 60 pictures a second
import { execFileSync } from 'node:child_process';
import { readdirSync, readFileSync, writeFileSync, existsSync } from 'node:fs';
import { join, resolve } from 'node:path';
for (const d of process.argv.slice(2).map((x) => resolve(x))) for (const t of readdirSync(d).filter((f) => f.endsWith('.tar'))) {
  const n = t.slice(0, -4); if (!existsSync(join(d, n))) execFileSync('tar', ['-xf', join(d, t), '-C', d]);
  const at = JSON.parse(readFileSync(join(d, n, 'times.json'), 'utf8')).filter((x, i, a) => !i || x[0] > a[i - 1][0]);
  writeFileSync(join(d, n, 'list.txt'), 'ffconcat version 1.0\n' + at.map(([s, f], i) => `file ${f}\nduration ${Math.min(5, (at[i + 1]?.[0] ?? s + 0.02) - s).toFixed(5)}`).join('\n') + `\nfile ${at.at(-1)[1]}\n`);
  execFileSync('ffmpeg', ['-v', 'error', '-y', '-f', 'concat', '-safe', '0', '-i', join(d, n, 'list.txt'), '-vf', 'fps=60,format=yuv420p', '-c:v', 'libx264', '-crf', '17', '-preset', 'fast', '-movflags', '+faststart', join(d, `${n}.mp4`)]);
  console.log(n, at.length, 'pictures', (at.at(-1)[0] - at[0][0]).toFixed(1), 's');
}
