// The search set's answers (search/queries.json) were read from each world's exported facts, whose hash the set holds. A
// template, a map or the exporter that changes those facts fails here, so the answers are read again (#8846). Beside
// the other client-eval tests, not in search/, as `pnpm test:client` runs this folder; needs no engine.
import { strict as assert } from 'node:assert';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { after, describe, test } from 'node:test';
import { exportFacts, outdated, SET } from './search/run.mjs';

const dir = mkdtempSync(join(tmpdir(), 'souls-search-facts-')), repo = resolve(import.meta.dirname, '../..');
after(() => rmSync(dir, { recursive: true, force: true })); // this run's own new folder
const facts = async (world, name) => { const out = join(dir, `${name}.facts.json`); await exportFacts(world, out); return readFileSync(out); };

describe('the search set and its worlds', { concurrency: true }, () => {
  for (const [name, world] of Object.entries(SET.worlds)) {
    test(`${name}: the set's answers were read from the facts it exports today`, async () => {
      assert.equal(outdated(name, world, await facts(world, name)), null);
    });
  }

  test('a kind drawn anew asks for nothing; a thing renamed or moved does (#11172)', async () => {
    const world = SET.worlds.hamlet, now = await facts(world, 'drawn');
    const said = (change) => { const f = JSON.parse(now); change(f); return outdated('hamlet', world, Buffer.from(JSON.stringify(f))); };
    assert.equal(said((f) => { f.kinds[0].hash = 'a'.repeat(64); }), null);
    assert.match(said((f) => { f.things.find((t) => t.name).name += ' two'; }) ?? 'nothing', /its exported facts changed/);
    assert.match(said((f) => { f.things[0].pose[0] += 1000; }) ?? 'nothing', /its exported facts changed/);
    assert.match(said((f) => { f.kinds[0].name += '-two'; }) ?? 'nothing', /its exported facts changed/);
  });

  test('a bench moved by a metre in Eden\'s template is named, with what to do', async () => {
    const template = JSON.parse(readFileSync(join(repo, SET.worlds.eden.template), 'utf8'));
    const bench = template.batches.flatMap((b) => b.ops).find((o) => o.op === 'place' && /\/bench@/.test(o.def));
    assert.ok(bench, 'Eden\'s template places a bench');
    bench.p[0] += 1;
    const changed = join(dir, 'changed.json');
    writeFileSync(changed, JSON.stringify(template));
    assert.match(outdated('eden', SET.worlds.eden, await facts({ ...SET.worlds.eden, template: changed }, 'changed')) ?? 'nothing', /^eden: its exported facts changed .*Read eden's answers again before moving the hash: .*README\.md/);
  });
});
