// tools/playtest's own unit tests (#6669): every tools/playtest/**/*.test.mjs runs in ci, in the `playtest` job when a
// file under tools/playtest changes and in the daily full run, except the ones left out (LEFT_OUT, each with why). A new
// test file runs in the `playtest` job by default.
// CLI: `node .github/scripts/playtest-tests.mjs` prints that set, one file per line, relative to the repo root.
import { readdirSync } from 'node:fs';
import { join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

export const PLAYTEST_DIR = 'tools/playtest';

/** Red today, and the fix is not a one-line one: a task of its own, then the file comes off this list. */
export const LEFT_OUT = {};

/** The media tools' tests that read a recording with ffmpeg and skip without it (#7684): the playtest job installs
 *  ffmpeg, so they run there with tools/playtest's own, and a change to them picks the job (ci-scope.mjs). */
export const MEDIA = ['tools/film/camera-reel/recording-meta.test.mjs', 'tools/film/launch-video/black-frames.test.mjs',
  'tools/film/launch-video/recording-meta.test.mjs', 'tools/proof/clip-meta.test.mjs', 'tools/film/recording-meta/meta.test.mjs',
  'tools/film/stream/stream.test.mjs',
  // these read the shipped models, which the job pulls (#8840)
  'tools/cdn/cdn.test.mjs', 'tools/cdn/manifest-integrity.test.mjs', 'tools/make/mars-fidelity/drop-node.test.mjs',
  'tools/make/mesh-floors/tops.test.mjs'];

/** The proof tools' tests that read text in a real page (#6497): the playtest job installs Playwright's Chromium, so
 *  they run there too, and a change to them picks the job (ci-scope.mjs). */
export const BROWSER = ['tools/film/camera-reel/reel.test.mjs', 'tools/proof/clip-privacy.test.mjs'];

/** Every tools/playtest test file, sorted, skipping node_modules. */
export function playtestTestFiles(root = '.') {
  const out = [];
  const walk = dir => {
    for (const e of readdirSync(join(root, dir), { withFileTypes: true })) {
      if (e.name === 'node_modules') continue;
      const p = `${dir}/${e.name}`;
      if (e.isDirectory()) walk(p);
      else if (e.isFile() && e.name.endsWith('.test.mjs')) out.push(p);
    }
  };
  walk(PLAYTEST_DIR);
  return out.sort();
}

/** The files the job runs: all but LEFT_OUT, then MEDIA and BROWSER. */
export function playtestSet(root = '.') {
  return [...playtestTestFiles(root).filter(f => !(f in LEFT_OUT)), ...MEDIA, ...BROWSER];
}

if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const root = relative(process.cwd(), resolve(fileURLToPath(new URL('../..', import.meta.url)))) || '.';
  console.log(playtestSet(root).join('\n'));
}
