#!/usr/bin/env node
// The static files the launcher serves beside the page (its --mars-web), apps/web/dist-assets: a copy of
// apps/web/public-assets plus the page's Draco decoder. /modular in it is the people's character set (the humanoid kit, its
// parts and rigs, the animated bodies and clips). Without it every world shows "The world could not be prepared:
// Person … could not be prepared" and draws no people (issue #395).
//
//   node tools/assets/mars-web.mjs            copy when the files changed, then check (pnpm predev, pnpm build)
//   node tools/assets/mars-web.mjs --check    check only, copy nothing: exit 1 when the character set is missing
//   node tools/assets/mars-web.mjs --force    copy even when nothing changed
//
// "Changed" is a stamp: sha256 over the path, size and mtime of every file of public-assets/, kept in
// dist-assets/.sim-build.json. When the stamp matches and the character set is complete the run is one directory walk.
// When the media is not pulled yet it warns and copies nothing (`pnpm dev` keeps starting, as with the media check).
import { isMain } from '../lib/is-main.mjs';
import { createHash } from 'node:crypto';
import { copyFileSync, cpSync, existsSync, mkdirSync, readdirSync, readFileSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { join, relative, sep } from 'node:path';
import { fileURLToPath } from 'node:url';

export const ROOT = fileURLToPath(new URL('../../', import.meta.url));
export const VIEWER = join(ROOT, 'apps/web');
const FROM = 'public-assets', TO = 'dist-assets';
export const OUT = join(VIEWER, TO);
export const STAMP = '.sim-build.json';
const PUBLIC = 'apps/web/public-assets/';

/** The character set, as paths relative to the site root with their sizes: every /modular file the media manifest
 *  lists, plus the kit files git tracks. */
export function characterSet(root = ROOT) {
  const manifest = JSON.parse(readFileSync(join(root, 'tools/assets/manifest.json'), 'utf8'));
  const files = manifest.files.filter(f => f.path.startsWith(PUBLIC + 'modular/')).map(f => ({ path: f.path.slice(PUBLIC.length), bytes: f.bytes }));
  for (const path of ['modular/humanoid/kit.json']) {
    const src = join(root, PUBLIC, path);
    files.push({ path, bytes: existsSync(src) ? statSync(src).size : undefined });
  }
  return files;
}

/** Character-set files missing from `dir` (a built site, or public-assets/), or of the wrong size. */
export function missingCharacters(dir, set = characterSet()) {
  return set.filter(({ path, bytes }) => {
    const p = join(dir, path);
    if (!existsSync(p)) return true;
    return bytes !== undefined && statSync(p).size !== bytes;
  }).map(f => f.path);
}

/** sha256 over every public file's relative path, size and mtime (symlinks followed). */
export function inputStamp(viewer = VIEWER) {
  const rows = [], root = join(viewer, FROM);
  const walk = dir => {
    for (const e of readdirSync(dir, { withFileTypes: true })) {
      const p = join(dir, e.name);
      let s; try { s = statSync(p); } catch { continue; } // a dangling link is not an input
      if (s.isDirectory()) walk(p);
      else if (s.isFile()) rows.push(`${relative(root, p).split(sep).join('/')}\0${s.size}\0${s.mtimeMs}`);
    }
  };
  walk(root);
  return createHash('sha256').update(rows.sort().join('\n')).digest('hex');
}

/** The page's Draco decoder (LiveWorld: `/mars-assets/draco/`), which the launcher answers from this site's `draco/`. The
 *  release's site gets it from the origin (assets-overlay.mjs); a local one had none, so on a world with no old process
 *  every Draco model failed to decode (Little Martians stayed teal spheres). Copied from the three the page decodes with. */
export const DRACO = join(ROOT, 'apps/web/node_modules/three/examples/jsm/libs/draco/gltf');
export function addDraco(out, from = DRACO) {
  if (!existsSync(from)) return;
  mkdirSync(join(out, 'draco'), { recursive: true });
  for (const name of ['draco_decoder.js', 'draco_decoder.wasm', 'draco_wasm_wrapper.js']) {
    const src = join(from, name), dst = join(out, 'draco', name);
    if (!existsSync(dst) || statSync(dst).size !== statSync(src).size) copyFileSync(src, dst);
  }
}

const readStamp = out => { try { return JSON.parse(readFileSync(join(out, STAMP), 'utf8')).inputs; } catch { return undefined; } };

/** public-assets/, file for file, and nothing left of an earlier copy. */
function copyPublic(viewer) {
  const out = join(viewer, TO);
  rmSync(out, { recursive: true, force: true });
  cpSync(join(viewer, FROM), out, { recursive: true, dereference: true });
}

/** `viewer`, `set` and `copy` are for tests; the defaults are this checkout's viewer and the plain copy. */
export function main(argv = process.argv.slice(2), log = console.log, { viewer = VIEWER, set = characterSet(), copy = copyPublic } = {}) {
  const check = argv.includes('--check'), force = argv.includes('--force');
  const out = join(viewer, TO);
  if (check) {
    const missing = missingCharacters(out, set);
    if (missing.length) { log(`mars-web: ${missing.length} of ${set.length} character files missing from ${relative(ROOT, out)} (first: ${missing.slice(0, 3).join(', ')}); run pnpm build:viewer`); return 1; }
    log(`mars-web: ${set.length} character files in ${relative(ROOT, out)}`); return 0;
  }
  const source = missingCharacters(join(viewer, FROM), set);
  if (source.length) { log(`warning: ${source.length} character files missing from ${PUBLIC} (people will not render); run pnpm assets:pull`); return 0; }
  const stamp = inputStamp(viewer);
  if (!force && readStamp(out) === stamp && !missingCharacters(out, set).length) { addDraco(out); return 0; }
  const t0 = Date.now();
  copy(viewer);
  const missing = missingCharacters(out, set);
  if (missing.length) { log(`mars-web: the copy left ${missing.length} character files out of ${relative(ROOT, out)} (first: ${missing.slice(0, 3).join(', ')})`); return 1; }
  addDraco(out);
  writeFileSync(join(out, STAMP), JSON.stringify({ inputs: stamp }) + '\n');
  log(`mars-web: copied to ${relative(ROOT, out)} in ${((Date.now() - t0) / 1000).toFixed(1)} s (${set.length} character files)`);
  return 0;
}

if (isMain(import.meta.url)) {
  try { process.exitCode = main(); } catch (e) { console.error(e.message); process.exitCode = 1; }
}
