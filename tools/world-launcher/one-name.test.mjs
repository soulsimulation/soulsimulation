// #894 (one name, decided 2026-11-04): the product is Souls, at soul.game; a character is a Soul, a world's creator is its god.
// "Sim" is retired and "Eden" is one world, never the product. This reads the text every world serves to agents and the
// pages' meta, as served (templates filled the way the server fills them), and fails on the retired names.
// Code identifiers (eden-god, eden_* tools, eden.mjs, X-Sim-* headers, `name: sim`) are out of scope (#890).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, rmSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';
import { REPO_ROOT } from '../lib/paths.mjs';

const read = (p) => readFileSync(new URL(`../../${p}`, import.meta.url), 'utf8');
const SERVED = ['tools/god-skill/SKILL.md',
  'apps/web/index.html', 'apps/web/changelog.html'];
const RETIRED = [/\bSim\b/, /\bEden worlds?\b/i, /\ban Eden world\b/i, /MMO World Simulator/, /\bEden Soul\b/, /\bin Eden\b(?! \d)/];
/** Still allowed, by name, until #949: "open Sim window" (shared with the pinned CLIs' printed approval lines) and the
 *  headings of the legacy edge skill and the built-in edge stub (pinned by tests on T3 paths). Nothing else may. */
const PENDING = /open(?:, signed-in)? Sim window|^# Eden — (?:skill|basic edge fallback)\b|admitted Eden actions/gm;

test('served skills, guides and page meta use the one product name', async (t) => {
  // the client's skill and instructions as the worlds serve them: the set v2/client/release.json pins
  const client = mkdtempSync(join(tmpdir(), 'one-name-')); t.after(() => rmSync(client, { recursive: true, force: true }));
  await (await import(pathToFileURL(join(REPO_ROOT, 'v2/client/pin.mjs')).href)).served({ out: client });
  const texts = [...SERVED.map((p) => [p, read(p)]), ...['skill.md', 'instructions.md'].map((f) => [`the served ${f}`, readFileSync(join(client, f), 'utf8')])];
  for (const [p, served] of texts) {
    const text = served.replace(PENDING, '(#949)');
    for (const re of RETIRED) { const m = text.match(re); assert.equal(m, null, `${p}: "${m?.[0]}" near "${m ? text.slice(Math.max(0, m.index - 40), m.index + 40) : ''}"`); }
  }
});
