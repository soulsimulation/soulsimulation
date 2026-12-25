// Trial encodes of a few public model files' pictures, several ways each. Runs on the test machine only.
// node trial.mjs --ktx <folder with bin and lib> --out <folder> [--only a,b] [--first] : numbers in trial.json, crops as png
import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync, writeFileSync, rmSync, statSync } from 'node:fs';
import { join } from 'node:path'; import { parseArgs } from 'node:util'; import { createRequire } from 'node:module';
import { globSync } from 'node:fs';
const { values: o } = parseArgs({ options: { ktx: { type: 'string' }, out: { type: 'string' }, only: { type: 'string' }, from: { type: 'string', default: '0' }, to: { type: 'string', default: '99' }, budget: { type: 'string', default: '420' } } });
const root = join(import.meta.dirname, '../../..'), store = join(root, 'node_modules/.pnpm'), dir = globSync('sharp@*', { cwd: store })[0];
const sharp = createRequire(join(store, dir, 'node_modules/sharp/package.json'))('sharp'); sharp.concurrency(2);
const t0 = Date.now(), left = () => +o.budget * 1000 - (Date.now() - t0), say = (...a) => console.log(((Date.now() - t0) / 1000).toFixed(1), ...a);
const env = { ...process.env, LD_LIBRARY_PATH: join(o.ktx, 'lib') }, ktx = (...a) => execFileSync(join(o.ktx, 'bin/ktx'), a.map(String), { env, stdio: ['ignore', 'pipe', 'pipe'], maxBuffer: 1e8 }).toString();
mkdirSync(o.out, { recursive: true }); const tmp = join(o.out, 'tmp'); mkdirSync(tmp, { recursive: true });
say(ktx('--version').trim());
const TODAY = { color: 1024, normal: 512, mr: 512, ao: 512 };
const FILES = [['geode', 'worlds/littlemartians-two/assets/exhibit-randy3.glb'], ['gruta', 'worlds/littlemartians-two/assets/exhibit-gruta-m-republica.glb'], ['pupila', 'worlds/littlemartians-two/assets/exhibit-pupila-corridor.glb'], ['tree', 'worlds/littlemartians-two/assets/exhibit-golden-gate-park-tree.glb'],
  ['kin-blue', 'worlds/core-assets/packs/kin-dark-blue.glb'], ['kalama', 'worlds/littlemartians-two/assets/character-kalama.glb'], ['lemuet', 'worlds/littlemartians/characters/colors-lemuet.glb'], ['tower', 'worlds/littlemartians/buildings/ceramic-tower.glb'],
  ['tool-camp', 'worlds/core-assets/mars/tool-camp.glb'], ['mimos', 'worlds/core-assets/mars-fidelity/mimos.glb'], ['writing', 'worlds/core-assets/renditions/815da2e2fa40e2cfe3989bfc19b872c5239b0d8c874c68f3da07393cf6264520.glb'], ['small-writing', 'worlds/core-assets/renditions/3503c5157b0fe5a4859c10603f810665d964eca0cdd7b37fe526755aad3ec4a0.glb'],
  ['gold', 'worlds/littlemartians-two/assets/exhibit-drive-c780e53b578a.glb'], ['red-glaze', 'worlds/littlemartians-two/assets/exhibit-drive-94727a7e61b6.glb'], ['porcelain', 'worlds/littlemartians-two/assets/exhibit-drive-16b887532619.glb'], ['skin', 'worlds/littlemartians-two/assets/exhibit-drive-9207a5e1c4b1.glb']];
function pictures(path) {
  const b = readFileSync(join(root, path)), jl = b.readUInt32LE(12), j = JSON.parse(b.toString('utf8', 20, 20 + jl)), at = 28 + jl, use = new Map();
  const add = (r, k) => { if (!r) return; const t = j.textures[r.index], x = t.extensions ?? {}, i = (x.EXT_texture_webp ?? x.EXT_texture_avif ?? t).source; use.set(i, new Set([...(use.get(i) ?? []), k])); };
  for (const m of j.materials ?? []) { const p = m.pbrMetallicRoughness ?? {}; add(p.baseColorTexture, 'color'); add(p.metallicRoughnessTexture, 'mr'); add(m.normalTexture, 'normal'); add(m.occlusionTexture, 'ao'); add(m.emissiveTexture, 'color'); }
  return { file: b.length, list: j.images.map((im, i) => { const v = j.bufferViews[im.bufferView], s = at + (v.byteOffset ?? 0); return { i, use: [...(use.get(i) ?? [])], bytes: v.byteLength, data: b.subarray(s, s + v.byteLength) }; }) };
}
const raw = async (img) => { const { data, info } = await sharp(img).removeAlpha().toColourspace('srgb').raw().toBuffer({ resolveWithObject: true }); return { data, w: info.width, h: info.height, c: info.channels }; };
function psnr(a, b, normal) {   // of the shown numbers; for normals also the mean angle in degrees
  let s = 0, n = 0, worst = 0, ang = 0, blocks = new Map();
  for (let y = 0; y < a.h; y++) for (let x = 0; x < a.w; x++) { const p = (y * a.w + x) * 3; let e = 0; for (let k = 0; k < 3; k++) e += (a.data[p + k] - b.data[p + k]) ** 2; s += e; n += 3; const q = (y >> 3) * 4096 + (x >> 3); blocks.set(q, (blocks.get(q) ?? 0) + e);
    if (normal) { const v = (d) => { const r = [d[p] / 127.5 - 1, d[p + 1] / 127.5 - 1, d[p + 2] / 127.5 - 1], l = Math.hypot(...r) || 1; return r.map((z) => z / l); }, [u, w] = [v(a.data), v(b.data)]; ang += Math.acos(Math.min(1, u[0] * w[0] + u[1] * w[1] + u[2] * w[2])); } }
  const e = [...blocks.values()].sort((x, y) => x - y), at = (q) => Math.sqrt(e[Math.floor(q * (e.length - 1))] / 192);
  return { psnr: +(10 * Math.log10(65025 / (s / n || 1e-9))).toFixed(2), blockRmsMedian: +at(.5).toFixed(2), blockRms99: +at(.99).toFixed(2), ...(normal ? { degrees: +(ang / (n / 3) * 180 / Math.PI).toFixed(2) } : {}) };
}
/** Three places of 1/8 of the picture's side: much going on, middling, smooth but not black. */
function places(a) {
  const S = Math.floor(Math.min(a.w, a.h) / 8), t = [];
  for (let y = 0; y + S <= a.h; y += S) for (let x = 0; x + S <= a.w; x += S) { let g = 0, m = 0; for (let j = 0; j < S - 1; j += 2) for (let i = 0; i < S - 1; i += 2) { const p = ((y + j) * a.w + x + i) * 3; g += Math.abs(a.data[p + 1] - a.data[p + 4]) + Math.abs(a.data[p + 1] - a.data[p + a.w * 3 + 1]); m += a.data[p + 1]; } const n = (S / 2) ** 2; if (m / n > 25) t.push({ x: x / a.w, y: y / a.h, s: S, g: g / n }); }
  t.sort((p, q) => q.g - p.g); return t.length ? [t[Math.floor(t.length * .05)], t[Math.floor(t.length * .5)], t[t.length - 1]] : [{ x: 0, y: 0, s: S, g: 0 }];
}
const crop = (img, a, p, to = 256) => { const w = Math.max(8, Math.round(p.s / a.full.w * a.w)), h = Math.max(8, Math.round(p.s / a.full.h * a.h)); return sharp(img).removeAlpha().extract({ left: Math.min(a.w - w, Math.round(p.x * a.w)), top: Math.min(a.h - h, Math.round(p.y * a.h)), width: w, height: h }).png().toBuffer(); };
const out = [];
for (const [name, path] of FILES.slice(+o.from, +o.to)) {
  if (o.only && !o.only.split(',').includes(name)) continue;
  const f = pictures(path), row = { name, path, file: f.file, pictures: [] }; out.push(row);
  for (const kind of ['color', 'normal', 'mr', 'ao']) {
    if (left() < 0) { say('out of time at', name, kind); break; }
    const mine = f.list.filter((x) => x.use.includes(kind)); if (!mine.length) continue;
    const meta = await Promise.all(mine.map((x) => sharp(x.data).metadata())), k = mine.map((x, i) => [meta[i].width * meta[i].height, i]).sort((a, b) => b[0] - a[0])[0][1], im = mine[k], { width: W, height: H } = meta[k];
    const linear = kind !== 'color', src = join(tmp, 'src.png'); await sharp(im.data).removeAlpha().png({ compressionLevel: 1 }).toFile(src);
    const four = (v) => Math.max(4, Math.round(v / 4) * 4), sizes = [...new Set([Math.min(TODAY[kind], Math.max(W, H)), Math.min(2 * TODAY[kind], Math.max(W, H))])];
    const orig = await raw(src), where = places(orig), pic = { kind, index: im.i, w: W, h: H, bytes: im.bytes, places: where, tries: [] }; row.pictures.push(pic);
    const base = `${name}-${kind}`; for (let p = 0; p < where.length; p++) writeFileSync(join(o.out, `${base}-orig-${p}.png`), await crop(src, { ...orig, full: orig }, where[p]));
    for (const size of sizes) {
      const s = size / Math.max(W, H), w = four(W * s), h = four(H * s), fmt = linear ? 'R8G8B8_UNORM' : 'R8G8B8_SRGB', common = ['--format', fmt, '--assign-tf', linear ? 'linear' : 'srgb', '--assign-primaries', 'bt709', '--generate-mipmap', '--width', w, '--height', h, ...(kind === 'normal' ? ['--normalize'] : []), '--threads', 4];
      ktx('create', ...common, src, join(tmp, 'plain.ktx2')); ktx('extract', '--level', 0, join(tmp, 'plain.ktx2'), join(tmp, 'plain.png')); const ref = await raw(join(tmp, 'plain.png'));
      const today = await sharp(im.data).removeAlpha().resize(w, h, { fit: 'fill', kernel: 'lanczos3' }).png().toBuffer();
      if (size === sizes[0]) for (let p = 0; p < where.length; p++) writeFileSync(join(o.out, `${base}-today-${p}.png`), await crop(today, { ...ref, full: orig }, where[p]));
      const ways = { e128: ['--encode', 'basis-lz', '--clevel', 2, '--qlevel', 128], e200: ['--encode', 'basis-lz', '--clevel', 2, '--qlevel', 200], e255: ['--encode', 'basis-lz', '--clevel', 2, '--qlevel', 255],
        u: ['--encode', 'uastc', '--uastc-quality', 2, '--zstd', 18], r05: ['--encode', 'uastc', '--uastc-quality', 2, '--uastc-rdo', '--uastc-rdo-l', .5, '--zstd', 18], r2: ['--encode', 'uastc', '--uastc-quality', 2, '--uastc-rdo', '--uastc-rdo-l', 2, '--zstd', 18], ...(linear ? {} : { r5: ['--encode', 'uastc', '--uastc-quality', 2, '--uastc-rdo', '--uastc-rdo-l', 5, '--uastc-rdo-d', 16384, '--zstd', 18] }),
        ...(kind === 'normal' ? { en255: ['--encode', 'basis-lz', '--clevel', 2, '--qlevel', 255, '--normal-mode'], un: ['--encode', 'uastc', '--uastc-quality', 2, '--normal-mode', '--zstd', 18] } : {}) };
      for (const [way, args] of Object.entries(ways)) {
        if (left() < 0) break;
        const to = join(tmp, 'x.ktx2'), t = Date.now(); try { ktx('create', ...common, ...args, src, to); } catch (e) { pic.tries.push({ size, way, error: String(e.stderr ?? e).slice(0, 300) }); say(base, size, way, 'FAILED', String(e.stderr ?? e).slice(0, 200)); continue; }
        const took = (Date.now() - t) / 1000, x = { size, w, h, way, bytes: statSync(to).size, seconds: +took.toFixed(1) };
        ktx('extract', '--level', 0, '--transcode', 'rgba8', to, join(tmp, 'x.png'));
        let png = readFileSync(join(tmp, 'x.png'));
        if (way.endsWith('n') || way === 'en255') { const { data, info } = await sharp(png).ensureAlpha().raw().toBuffer({ resolveWithObject: true }), n = Buffer.alloc(info.width * info.height * 3); for (let i = 0; i < info.width * info.height; i++) { const a = data[i * 4] / 127.5 - 1, b = data[i * 4 + 3] / 127.5 - 1; n[i * 3] = data[i * 4]; n[i * 3 + 1] = data[i * 4 + 3]; n[i * 3 + 2] = Math.round((Math.sqrt(Math.max(0, 1 - a * a - b * b)) + 1) * 127.5); } png = await sharp(n, { raw: { width: info.width, height: info.height, channels: 3 } }).png().toBuffer(); }
        Object.assign(x, psnr(ref, await raw(png), kind === 'normal')); pic.tries.push(x);
        for (let p = 0; p < where.length; p++) writeFileSync(join(o.out, `${base}-${size}-${way}-${p}.png`), await crop(png, { ...ref, full: orig }, where[p]));
        say(base, size, way, (x.bytes / 1e3).toFixed(0) + ' kB', x.psnr + ' dB', x.degrees ?? '', took.toFixed(1) + ' s');
      }
    }
  }
  writeFileSync(join(o.out, 'trial.json'), JSON.stringify(out, null, 1));
}
rmSync(tmp, { recursive: true, force: true }); say('done');
