// A template published from a seed's public support (`templates`, installed as publish-template) is one the same
// build's `worldd fork --template` accepts: its sealed header's kind pins are the seed's boot pins. The world is a rack
// bay and an upright, kinds whose entries join parts, so their pins follow their entries (0.135): published from the
// facts alone (`import_eden::load`), those pins differed and the fork was refused `template-pins-mismatch` (0.142, the
// Mars camp's rack, shade and loading yards). A world forked from a template has the punts and courses a world seeded
// from the same facts and entries starts with (`worldd::courses`): before, a world made from Eden's template had no
// punts, and its rides and boats no courses. Drives the built programs, as the ops tests do:
//   cargo build -p worldd -p templates && node --test tools/templates/publish.test.mjs   (from v2/)
// The Eden case needs Eden 2026's facts (`node v2/tools/import-eden/export/export.ts` from the repository root, or
// EDEN_FACTS); without them it says so and is skipped, as the Eden tests of `cargo test -p worldd` are ignored.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { chmodSync, copyFileSync, cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { WORLD_PARTS } from '../ops/archive-world.mjs';

const V2 = resolve(import.meta.dirname, '../..'), KINDS = resolve(V2, '../content/kinds');
const EDEN = process.env.EDEN_FACTS ? resolve(process.env.EDEN_FACTS) : resolve(V2, '../.local/import-eden/eden-2026.facts.json');
const BIN = join(process.env.CARGO_TARGET_DIR ? resolve(V2, process.env.CARGO_TARGET_DIR) : join(V2, 'target'), 'debug');

/** A rack bay and an upright standing on the ground: no slots in the facts (import-eden's joining fixture). */
const FACTS = {
  format: 'souls/import-eden/1',
  kinds: [
    { ref: 't-bay@1', hash: 'aa', name: 'mars:rack_bay', form: 'point' },
    { ref: 't-upright@1', hash: 'bb', name: 'mars:rack_upright', form: 'point' },
  ],
  things: [
    { id: 'e_bay', def: 't-bay@1', ref: 't-bay@1', parent: null, pose: [0, 0, 0, 0], world: [0, 0, 0, 0], scale_ppm: 1000000 },
    { id: 'e_upright', def: 't-upright@1', ref: 't-upright@1', parent: null, pose: [3000, 0, 0, 0], world: [3000, 0, 0, 0], scale_ppm: 1000000 },
  ],
  doors: [],
  places: [],
  ground: { tileM: 2, tiles: [{ tx: 0, tz: 0, heights: 'AAAAAOgDAADQBwAAAAAAAOgDAADQBwAADP7///QBAADcBQAA', classes: 'AAECAw==' }] },
  bake: { things: 2 },
  byRef: { 't-bay@1': 1, 't-upright@1': 1 },
};

const run = (program, args, timeout = 120_000) => spawnSync(join(BIN, program), args, { encoding: 'utf8', timeout, maxBuffer: 1 << 28 });

/** The things `worldd seed` put on a course, as it printed them: `{ x, z, loop }` (m; the loop's period and start, none for a boat). */
function seededCourses(stdout) {
  const lines = [...new Set(stdout.split('\n'))];
  return lines.flatMap((l) => {
    const m = /^(?:punt|ride|boat): .*? at (-?[\d.]+),(-?[\d.]+) m(?:, plank at \S+ m)?(?:, loop (\d+) us from (\d+) us)?$/.exec(l);
    return m ? [{ x: +m[1], z: +m[2], loop: m[3] && `${m[3]} ${m[4]}` }] : [];
  });
}

/** The things on a course in a world's newest checkpoint (`templates courses`): `{ x, z, loop }`. */
function treeCourses(checkpoints) {
  const r = run('templates', ['courses', checkpoints], 600_000);
  assert.equal(r.status, 0, `courses: ${r.stderr}`);
  return r.stdout.trim().split('\n').filter(Boolean).map((l) => {
    const m = /^course: \S+ at (-?[\d.]+),(-?[\d.]+) m, loop (\d+) us from (\d+) us$/.exec(l);
    assert.ok(m, l);
    return { x: +m[1], z: +m[2], loop: `${m[3]} ${m[4]}` };
  });
}

/** Each course the seed printed is on a thing of the fork at the same place (to the mm it prints), with the same loop. */
function assertSameCourses(seeded, forked) {
  assert.ok(seeded.length > 0, 'the seed put something on a course');
  const left = [...forked];
  for (const c of seeded) {
    const k = left.findIndex((f) => Math.abs(f.x - c.x) <= 0.0015 && Math.abs(f.z - c.z) <= 0.0015 && (!c.loop || f.loop === c.loop));
    assert.ok(k >= 0, `the forked world has the seeded course at ${c.x},${c.z} m${c.loop ? ` (loop ${c.loop})` : ''}; it has ${forked.length} courses`);
    left.splice(k, 1);
  }
  assert.deepEqual(left, [], 'and no other');
}

/** `worldd seed --souls 0` of `facts` with `entries` (support), `templates` publishing it as `name`, and `worldd fork
 *  --template` of it: the seed's output and the forked world's folder. */
function seedPublishFork(d, facts, entries, name, extra = [], timeout = 120_000) {
  const support = join(d, 'support'), out = join(d, 'out'), forked = join(d, 'forked');
  const seeded = run('worldd', ['seed', '--facts', facts, '--entries', entries, '--souls', '0', ...extra, '--dir', support], timeout);
  assert.equal(seeded.status, 0, `seed: ${seeded.stderr}`);
  const published = run('templates', [facts, out, '--name', name, '--support', support], timeout);
  assert.equal(published.status, 0, `publish: ${published.stderr}`);
  const template = join(out, name);
  const fork = run('worldd', ['fork', '--from', join(template, 'ckpt'), '--template', template, '--to', forked, '--through', `${'ab'.repeat(16)}:1`, '--scope', 'cd'.repeat(16)], timeout);
  assert.equal(fork.status, 0, `fork: ${fork.stderr}`);
  return { seeded: seeded.stdout, forked };
}

test('a template published from a seed forks with the same build, and is never written over', () => {
  for (const p of ['worldd', 'templates']) assert.ok(existsSync(join(BIN, p)), `${join(BIN, p)}: cargo build -p worldd -p templates first`);
  const d = mkdtempSync(join(tmpdir(), 'tpl-publish-'));
  try {
    const facts = join(d, 'facts.json'), entries = join(d, 'entries'), support = join(d, 'support'), out = join(d, 'out');
    writeFileSync(facts, JSON.stringify(FACTS));
    mkdirSync(entries);
    for (const f of readdirSync(join(KINDS, 'construction')).filter((f) => f.endsWith('.json'))) copyFileSync(join(KINDS, 'construction', f), join(entries, f));
    copyFileSync(join(KINDS, 'body/humanoid.json'), join(entries, 'humanoid.json'));

    const seeded = run('worldd', ['seed', '--facts', facts, '--entries', entries, '--souls', '0', '--at', '0,0', '--dir', support]);
    assert.equal(seeded.status, 0, `seed: ${seeded.stderr}`);

    const published = run('templates', [facts, out, '--name', 'yard', '--support', support]);
    assert.equal(published.status, 0, `publish: ${published.stderr}`);
    assert.match(published.stdout, /^template yard: lineage [0-9a-f]{32}/);
    for (const f of ['template', 'header', 'boot', 'facts.json', 'entry.json', 'ckpt']) assert.ok(existsSync(join(out, 'yard', f)), f);
    assert.ok(existsSync(join(out, 'yard.source')), 'its source checkpoint beside it');
    assert.ok(!existsSync(join(out, '.yard.partial')), 'renamed into place when whole');
    const again = run('templates', [facts, out, '--name', 'yard', '--support', support]);
    assert.notEqual(again.status, 0);
    assert.match(again.stderr, /template-exists/);
    assert.match(run('templates', [facts, out, '--name', 'Yard', '--support', support]).stderr, /template-name-invalid/);

    const template = join(out, 'yard'), forked = join(d, 'forked');
    const fork = run('worldd', ['fork', '--from', join(template, 'ckpt'), '--template', template, '--to', forked, '--through', `${'ab'.repeat(16)}:1`, '--scope', 'cd'.repeat(16)]);
    assert.equal(fork.status, 0, `fork: ${fork.stderr}`);
    assert.equal(JSON.parse(readFileSync(join(forked, 'world.json'), 'utf8')).fork, true);
    // #7582: what the archive reads of a made world (archive-world.mjs WORLD_PARTS) is what the fork lays down; the log
    // comes with the first serve. It read `ckpt`, which only a template has, and every archive was refused.
    for (const part of ['metadata', 'facts', 'checkpoints']) assert.ok(existsSync(join(forked, WORLD_PARTS[part])), `the fork has the archive's ${part} (${WORLD_PARTS[part]})`);
    assert.ok(readdirSync(join(forked, WORLD_PARTS.checkpoints)).length > 0, 'with a checkpoint in it');
  } finally {
    rmSync(d, { recursive: true, force: true });
  }
});

test('a world forked from a template has the courses a seeded world starts with', () => {
  const d = mkdtempSync(join(tmpdir(), 'tpl-courses-'));
  try {
    // The yard with Eden's balloon beside it: a ride that flies a loop from its stop, so the world gives it a course.
    const facts = join(d, 'facts.json'), entries = join(d, 'entries');
    writeFileSync(facts, JSON.stringify({
      ...FACTS,
      kinds: [...FACTS.kinds, { ref: 't-balloon@1', hash: 'cc', name: 'eden:balloon', form: 'point' }],
      things: [...FACTS.things, { id: 'e_balloon', def: 't-balloon@1', ref: 't-balloon@1', parent: null, pose: [-3000, 0, 0, 0], world: [-3000, 0, 0, 0], scale_ppm: 1000000, name: 'balloon-1' }],
      bake: { things: 3 },
      byRef: { ...FACTS.byRef, 't-balloon@1': 1 },
    }));
    mkdirSync(entries);
    for (const f of readdirSync(join(KINDS, 'construction')).filter((f) => f.endsWith('.json'))) copyFileSync(join(KINDS, 'construction', f), join(entries, f));
    copyFileSync(join(KINDS, 'body/humanoid.json'), join(entries, 'humanoid.json'));
    copyFileSync(join(KINDS, 'rides/balloon.json'), join(entries, 'balloon.json'));
    const { seeded, forked } = seedPublishFork(d, facts, entries, 'yard', ['--at', '0,0']);
    const want = seededCourses(seeded);
    assert.equal(want.length, 1, `the seed gives the balloon its course: ${seeded}`);
    assertSameCourses(want, treeCourses(join(forked, 'checkpoints')));
  } finally {
    rmSync(d, { recursive: true, force: true });
  }
});

test('a world forked from the published eden-2026 has a seeded Eden\'s punts and courses', { skip: !existsSync(EDEN) && `no Eden 2026 facts at ${EDEN}` }, () => {
  const d = mkdtempSync(join(tmpdir(), 'tpl-eden-'));
  try {
    const { seeded, forked } = seedPublishFork(d, EDEN, KINDS, 'eden-2026', [], 1_800_000);
    const want = seededCourses(seeded);
    assert.ok(want.some((c) => c.loop) && want.length > 1, `Eden's seed puts punts and rides on courses: ${want.length}`);
    assertSameCourses(want, treeCourses(join(forked, 'checkpoints')));
    console.log(`eden-2026: ${want.length} things on a course in the seed and in the forked world`);
  } finally {
    rmSync(d, { recursive: true, force: true });
  }
});

// #9562: a release that carries Eden's facts replaces the template the catalogue held, on a machine whose worlds were
// made from it: release.sh's own `placement`, with the built worldd and publish-template. The worlds that exist keep
// every byte, still open, and the next new world has the release's facts.
const hashed = (root) => Object.fromEntries(readdirSync(root, { recursive: true }).sort().filter((f) => statSync(join(root, f)).isFile())
  .map((f) => [f, `${createHash('sha256').update(readFileSync(join(root, f))).digest('hex')} ${statSync(join(root, f)).mtimeMs}`]));
const settings = (facts) => JSON.parse(readFileSync(facts, 'utf8')).things.filter((t) => t.params !== undefined).length;

/** The template `eden-2026` published from `before` with `kinds`, a world forked from it, then the release's placement
 *  carrying `after`. */
function placed(d, before, after, kinds, timeout) {
  const data = join(d, 'data'), etc = join(d, 'etc'), lib = join(d, 'lib'), shim = join(d, 'shim'), sha = 'c'.repeat(40);
  const rel = join(data, 'releases', sha), worlds = join(data, 'worlds/worlds'), tpl = join(lib, 'templates');
  const { forked } = seedPublishFork(join(d, 'first'), before, kinds, 'eden-2026', ['--at', '1.5,-0.5'], timeout);
  for (const p of [worlds, tpl, etc, shim, join(d, 'units'), join(lib, 'ops'), join(rel, 'bin'), join(rel, 'ops'), join(rel, 'reseed'), join(rel, 'moved'), join(rel, 'templates/eden-2026')]) mkdirSync(p, { recursive: true });
  cpSync(join(d, 'first/out/eden-2026'), join(tpl, 'eden-2026'), { recursive: true });
  cpSync(forked, join(worlds, 'made-before'), { recursive: true });
  cpSync(kinds, join(rel, 'reseed/kinds'), { recursive: true });
  copyFileSync(after, join(rel, 'templates/eden-2026/facts.json'));
  copyFileSync(join(BIN, 'templates'), join(rel, 'bin/templates'));
  const worldd = readFileSync(join(BIN, 'worldd')), pin = `1220${createHash('sha256').update(worldd).digest('hex')}`;
  const units = join(d, 'units.tar');
  assert.equal(spawnSync('tar', ['-cf', units, '-C', join(d, 'units'), '.']).status, 0);
  const unitsPin = `1220${createHash('sha256').update(readFileSync(units)).digest('hex')}`;
  for (const [p, name, from] of [[pin, 'worldd', join(BIN, 'worldd')], [unitsPin, 'units.tar', units]]) {
    mkdirSync(join(data, 'worlds/builds', p), { recursive: true });
    copyFileSync(from, join(data, 'worlds/builds', p, name));
  }
  writeFileSync(join(rel, 'manifest.json'), `{"commit":"${sha}","version":"0","artifacts":[\n{"name":"worldd","hash":"${pin}","bytes":${worldd.length}},\n{"name":"units.tar","hash":"${unitsPin}","bytes":1}\n],"served":[\n]}\n`);
  copyFileSync(join(BIN, 'worldd'), join(lib, 'worldd'));
  writeFileSync(join(etc, 'host.key'), 'ab'.repeat(32));
  writeFileSync(join(etc, 'placement.json'), JSON.stringify({ build: pin, templates: tpl, library: lib }));
  // systemctl: every service runs but the placing one; nothing real is asked
  writeFileSync(join(shim, 'systemctl'), '#!/bin/sh\ncase "$*" in *souls-place.service|is-failed*) exit 1 ;; esac\nexit 0\n');
  chmodSync(join(shim, 'systemctl'), 0o755);
  const was = hashed(worlds), start = performance.now();
  const r = spawnSync('bash', [join(V2, 'tools/ops/release/release.sh'), 'placement', sha, 'run'], { encoding: 'utf8', timeout, maxBuffer: 1 << 28,
    env: { ...process.env, PATH: `${shim}:${process.env.PATH}`, RELEASE_DATA: data, WORLDS_ROOT: join(data, 'worlds'), RELEASE_ETC: etc, RELEASE_LIB: lib, RELEASE_UNITS: join(d, 'units'), RELEASE_SERVICES: 'none' } });
  assert.equal(r.status, 0, r.stdout + r.stderr);
  const took = Math.round(performance.now() - start);
  assert.ok(Object.keys(was).length > 5, 'the world made before is there to compare');
  assert.deepEqual(hashed(worlds), was, 'the world made before keeps every byte and every time');
  assert.equal(readFileSync(join(tpl, 'eden-2026/entry.json'), 'utf8'), readFileSync(join(tpl, '.aside/eden-2026.own/entry.json'), 'utf8'), 'people arrive where they did');
  assert.equal(readFileSync(join(tpl, '.aside/eden-2026.own/facts.json'), 'utf8'), readFileSync(before, 'utf8'), 'the old facts are kept');
  const next = join(d, 'made-after'), made = join(tpl, 'eden-2026');
  const fork = run('worldd', ['fork', '--from', join(made, 'ckpt'), '--template', made, '--to', next, '--through', `${'ab'.repeat(16)}:2`, '--scope', 'ce'.repeat(16)], timeout);
  assert.equal(fork.status, 0, `fork: ${fork.stderr}`);
  assert.equal(readFileSync(join(next, 'facts.json'), 'utf8'), readFileSync(after, 'utf8'), 'a new world has the release\'s facts');
  // the world made before still opens on this build (on a copy: opening is allowed to write)
  const copy = join(d, 'opened');
  cpSync(join(worlds, 'made-before'), copy, { recursive: true });
  const open = run('worldd', ['entries', 'plan', '--dir', copy, '--kinds', kinds], timeout);
  assert.equal(open.status, 0, `open: ${open.stdout}${open.stderr}`);
  return { said: r.stdout, took, next, old: join(worlds, 'made-before'), tpl };
}

/** `world-restore.sh` of the world in `world`, with the templates in `tpl`: the built worldd forks; `ops`, a stand-in
 *  for the bucket's part, brings back what the real one does of the world's own (its header, facts.json and world.json;
 *  no facts.json when `lost`, the line it then prints for that store) and copies the support beside it. Returns the run and the folder it restored to. */
function restored(d, name, world, tpl, { lost = null, timeout = 120_000 } = {}) {
  const root = join(d, name), ops = join(root, 'ops'), instance = JSON.parse(readFileSync(join(world, 'world.json'), 'utf8')).name;
  const [lineage, zone, counter] = instance.split('-');
  mkdirSync(join(root, 'directory'), { recursive: true });
  mkdirSync(join(root, 'worlds'));
  writeFileSync(join(root, 'directory/world-list'), JSON.stringify({ worlds: [{ name: 'made-before', lineage, zone: `${zone}:${counter}`, creator: `${'ab'.repeat(16)}:1`, template: 'eden-2026' }] }));
  const build = `1220${createHash('sha256').update(readFileSync(join(BIN, 'worldd'))).digest('hex')}`;
  writeFileSync(ops, `#!/usr/bin/env bash
set -e
to=$4 from=$6
mkdir -p "$to"
for f in header world.json${lost === null ? ' facts.json' : ''}; do cp "${world}/$f" "$to/$f"; done
echo "${lost ?? 'store facts: 1 files, 1 bytes'}"
for f in "$from"/*; do case \${f##*/} in checkpoints | log | tokens) ;; *) [ -e "$to/\${f##*/}" ] || cp -R "$f" "$to/" ;; esac; done
echo "world-restore: $2 records 0 to 1, checkpoint 1, 2 stores, header x, build ${build}"
`);
  chmodSync(ops, 0o755);
  const r = spawnSync('bash', [join(V2, 'tools/ops/world-restore.sh'), 'made-before', '--to', root, '--store', 'none', '--worldd', join(BIN, 'worldd'), '--templates', tpl, '--ops', ops],
    { encoding: 'utf8', timeout, maxBuffer: 1 << 28 });
  return { r, to: join(root, 'worlds', instance), left: readdirSync(join(root, 'worlds')) };
}
/** A world's files by hash, but its checkpoints, log and tokens: the bucket's part, which the real restore makes from the
 *  bucket and never takes from the support (world_restore.rs SUPPORT names neither), so the stand-in leaves them out. */
const support = (dir) => Object.fromEntries(Object.entries(hashed(dir)).filter(([f]) => !/^(checkpoints|log|tokens)/.test(f)).map(([f, h]) => [f, h.split(' ')[0]]));
/** The world made before the template changed comes back with its own support, byte for byte; without its template it
 *  is refused by name and nothing is left. */
function restoresTheOld(d, old, tpl, timeout) {
  const back = restored(d, 'restore-old', old, tpl, { timeout });
  assert.equal(back.r.status, 0, back.r.stdout + back.r.stderr);
  assert.match(back.r.stdout, /its support is a fork of .*\/\.aside\/eden-2026/);
  assert.deepEqual(support(back.to), support(old), 'the same bytes as before');
  const only = join(d, 'only-new');
  cpSync(join(tpl, 'eden-2026'), join(only, 'eden-2026'), { recursive: true });
  const gone = restored(d, 'restore-gone', old, only, { timeout });
  assert.equal(gone.r.status, 2, gone.r.stdout + gone.r.stderr);
  assert.match(gone.r.stderr, /world-restore: missing: the eden-2026 that made-before was made from .*; tried; .*only-new\/eden-2026: made from other facts$/m);
  assert.deepEqual(gone.left, []);
}

test('a release that carries a template\'s facts changes what new worlds start with, and no world that exists', () => {
  const d = mkdtempSync(join(tmpdir(), 'tpl-placed-'));
  try {
    const before = join(d, 'before.json'), after = join(d, 'after.json'), kinds = join(d, 'kinds');
    writeFileSync(before, JSON.stringify(FACTS));
    const more = { id: 'e_upright2', def: 't-upright@1', ref: 't-upright@1', parent: null, pose: [6000, 0, 0, 0], world: [6000, 0, 0, 0], scale_ppm: 1000000 };
    writeFileSync(after, JSON.stringify({ ...FACTS, things: [...FACTS.things.map((t) => ({ ...t, params: '{"tint":"red"}' })), more], bake: { things: 3 }, byRef: { ...FACTS.byRef, 't-upright@1': 2 } }));
    mkdirSync(kinds);
    for (const f of readdirSync(join(KINDS, 'construction')).filter((f) => f.endsWith('.json'))) copyFileSync(join(KINDS, 'construction', f), join(kinds, f));
    copyFileSync(join(KINDS, 'body/humanoid.json'), join(kinds, 'humanoid.json'));
    const { said, old, next, tpl } = placed(d, before, after, kinds, 120_000);
    assert.match(said, /^placement: eden-2026: facts before: 2 things, 0 with settings, 0 naming an entry; after: 3 things, 2 with settings, 0 naming an entry; 1 added, 0 removed$/m);
    restoresTheOld(d, old, tpl, 120_000);
    // a world made after it is a fork of the new one
    assert.match(restored(d, 'restore-new', next, tpl).r.stdout, /its support is a fork of .*\/templates\/eden-2026$/m);
    // no facts of the world's own in the bucket: never a guess
    // (a copy with no file in it is none: the facts in the folder are then the fork's, which would fit itself)
    for (const [k, line] of ['', 'store facts: 0 files, 0 bytes'].entries()) {
      const lost = restored(d, `restore-lost-${k}`, old, tpl, { lost: line });
      assert.equal(lost.r.status, 2, lost.r.stdout);
      assert.match(lost.r.stderr, /the bucket holds no facts\.json of made-before's own/);
      assert.deepEqual(lost.left, []);
    }
    // The same facts with one kind more in the library, as each release makes the repository's own templates again: the
    // restore said `restored` and the world's start refused it (served-fork-support-mismatch).
    copyFileSync(join(KINDS, 'rides/balloon.json'), join(kinds, 'balloon.json'));
    seedPublishFork(join(d, 'more'), before, kinds, 'eden-2026', ['--at', '1.5,-0.5']);
    const more2 = restored(d, 'restore-more', old, join(d, 'more/out'));
    assert.equal(more2.r.status, 2, more2.r.stdout + more2.r.stderr);
    assert.match(more2.r.stderr, /missing: the eden-2026 that made-before was made from .*: the same facts, but \d+ of its kinds are at another revision, or not among the world's$/m);
  } finally {
    rmSync(d, { recursive: true, force: true });
  }
});

test('the same with Eden itself: its template from before the settings, then the repository\'s', { skip: !existsSync(EDEN) && `no Eden 2026 facts at ${EDEN}` }, () => {
  const d = mkdtempSync(join(tmpdir(), 'tpl-placed-eden-'));
  try {
    // EDEN_FACTS_BEFORE: an older export; without one, today's with its settings taken away
    let before = process.env.EDEN_FACTS_BEFORE;
    if (!before) {
      const f = JSON.parse(readFileSync(EDEN, 'utf8'));
      for (const t of f.things) delete t.params;
      writeFileSync(before = join(d, 'before.json'), JSON.stringify(f));
    }
    assert.equal(settings(before), 0);
    assert.ok(settings(EDEN) > 4000, 'today\'s Eden carries its settings');
    const { said, took, old, tpl } = placed(d, before, EDEN, KINDS, 1_800_000);
    restoresTheOld(d, old, tpl, 1_800_000);
    console.log(`${said.split('\n').filter((l) => l.includes('eden-2026')).join('\n')}\nplacement of Eden's template alone: ${took} ms`);
  } finally {
    rmSync(d, { recursive: true, force: true });
  }
});
