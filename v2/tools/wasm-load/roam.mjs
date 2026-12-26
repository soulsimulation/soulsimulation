// The page's reading of a thing the world itself moves is the world's (#10179): the walks and changes `wasm-load roam`
// printed, read here from the same bytes with replica's WASM build (`roamAt`), number for number. Then what the page
// draws, straight between readings 100 ms apart, against the readings between.
// Usage: node roam.mjs <pkg dir> <file of `wasm-load roam`>
import { readFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const [pkgDir, file] = process.argv.slice(2);
if (!pkgDir || !file) throw new Error('usage: node roam.mjs <pkg dir> <file>');
const replica = await import(pathToFileURL(resolve(pkgDir, 'replica.js')).href);
replica.initSync({ module: readFileSync(join(pkgDir, 'replica_bg.wasm')) });

const ROW = 10;
const bytes = (hex) => Uint8Array.from(hex.match(/../g) ?? [], (b) => parseInt(b, 16));
const cases = readFileSync(file, 'utf8').trim().split('\n').map((l) => JSON.parse(l));
let numbers = 0, other = 0, worst = 0, ms = 0, reads = 0;
for (const c of cases) {
  const [walk, change] = [bytes(c.walk), bytes(c.change)];
  for (const w of c.windows) {
    const got = replica.roamAt(walk, change, BigInt(w.from), BigInt(w.step), w.rows.length / ROW);
    if (got.length !== w.rows.length) throw new Error(`${got.length} numbers, not ${w.rows.length}`);
    w.rows.forEach((v, i) => { numbers++; if (Number(got[i]) !== v) other++; });
    const start = performance.now();
    const drawn = replica.roamAt(walk, change, BigInt(w.from), 100_000n, 201);
    ms += performance.now() - start; reads += 201;
    const between = replica.roamAt(walk, change, BigInt(w.from), 10_000n, 2001);
    for (let i = 0; i < 2000; i++) {
      const a = Math.floor(i / 10) * ROW, u = (i % 10) / 10;
      const off = (k) => Number(drawn[a + k]) * (1 - u) + Number(drawn[a + ROW + k]) * u - Number(between[i * ROW + k]);
      worst = Math.max(worst, Math.hypot(off(0), off(2)));
    }
  }
}
console.log(`roam: ${cases.length} walks, ${numbers} numbers read natively and by the page's build, ${other} differ; straight between readings 100 ms apart at most ${(worst / 1000).toFixed(2)} mm off; ${(ms * 1000 / reads).toFixed(2)} us a reading`);
if (!numbers || other || worst >= 5000) process.exit(1);
