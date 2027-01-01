#!/usr/bin/env node
// How far two runs' frames are apart (#9590): node tools/page/look-proof/compare.mjs <run a> <run b>. Same file names are compared.
import { createRequire } from 'node:module';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

/** Pixels that differ at all, and by more than 8 of 255 in a channel; the largest difference; and the whole-pixel shift
 *  (within 2) of `b` that fits `a` best, which is 0,0 for two frames of one camera. */
export function difference(a, b) {
  if (a.width !== b.width || a.height !== b.height) return { size: false };
  const { width: w, height: h } = a; let any = 0, clear = 0, max = 0;
  for (let i = 0; i < a.data.length; i += 4) { const d = Math.max(Math.abs(a.data[i] - b.data[i]), Math.abs(a.data[i + 1] - b.data[i + 1]), Math.abs(a.data[i + 2] - b.data[i + 2])); if (d) any++; if (d > 8) clear++; if (d > max) max = d; }
  let best = Infinity, shift = [0, 0];
  if (any) for (const [dx, dy] of [[0, 0], ...[-2, -1, 0, 1, 2].flatMap((x) => [-2, -1, 0, 1, 2].map((y) => [x, y])).filter(([x, y]) => x || y)]) {
    let sum = 0; for (let y = 2; y < h - 2; y += 3) for (let x = 2; x < w - 2; x += 3) sum += Math.abs(a.data[(y * w + x) * 4 + 1] - b.data[((y + dy) * w + x + dx) * 4 + 1]);
    if (sum < best) { best = sum; shift = [dx, dy]; }
  }
  return { size: true, any, clear, max, share: any / (w * h), shift };
}
if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const { PNG } = createRequire(new URL('../../../apps/web/package.json', import.meta.url))('pngjs'), [a, b] = process.argv.slice(2);
  const files = readdirSync(a).filter((f) => f.endsWith('.png') && !f.startsWith('sheet-') && readdirSync(b).includes(f));
  if (!files.length) { console.error('compare: the two runs share no frame'); process.exit(1); }
  for (const f of files) { const d = difference(PNG.sync.read(readFileSync(join(a, f))), PNG.sync.read(readFileSync(join(b, f)))); console.log(d.size ? `${f}: shift ${d.shift.join(',')} px, ${d.any} pixels differ (${(d.share * 100).toFixed(3)}%), ${d.clear} by more than 8 of 255, largest ${d.max}` : `${f}: sizes differ`); }
}
