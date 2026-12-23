// #9580: a world made with New world comes back from its backup after a later release. A world is forked from
// `pond-village` as one release publishes it (the repository's facts seeded with that release's whole kind library),
// served with a store and a backup that are folders, and lost. The next release publishes `pond-village` again with
// its own kinds, as every release does. `world-restore.sh` then brings the world back with the catalogue holding only
// the new template: the restored world starts, and its facts and support are the lost world's byte for byte. Before,
// its support was a fork of the template of that day: the restore said "restored" and the world's start refused
// (`served-fork-support-mismatch`).
//
// A world whose support never shipped (it has not started on a build that ships it) is refused with the reason and
// nothing is left; with the template its release made (`--templates`), it comes back. So is a world whose copy of its
// own support in the bucket does not fit it: that copy is taken away whole, and the template's fork is used if it fits.
//
// Drives the built programs:   cargo build -p worldd -p templates -p ops -p supervisor && node --test tools/ops/restore-after-release.test.mjs
//   MADE_BIN, MADE_ROOT   an earlier release's built programs (worldd, templates) and its checkout: the world is then
//                         made by that release from its own template. Without them, "the release before" is this
//                         build with one kind fewer in its library.
//   RESTORE_V2, RESTORE_BIN   another checkout's v2/ and its programs to serve and restore with (a control).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { copyFileSync, cpSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

const HERE_V2 = resolve(import.meta.dirname, '../..');
const V2 = process.env.RESTORE_V2 ? resolve(process.env.RESTORE_V2) : HERE_V2;
const BIN = process.env.RESTORE_BIN ? resolve(process.env.RESTORE_BIN)
  : join(process.env.CARGO_TARGET_DIR ? resolve(HERE_V2, process.env.CARGO_TARGET_DIR) : join(HERE_V2, 'target'), 'debug');
const ROOT = resolve(V2, '..');
const MADE_BIN = process.env.MADE_BIN ? resolve(process.env.MADE_BIN) : BIN;
const MADE_ROOT = process.env.MADE_ROOT ? resolve(process.env.MADE_ROOT) : null;
const NAME = 'pond-village', SLUG = 'made-before', CREATOR = `${'ab'.repeat(16)}:1`, SCOPE = 'cd'.repeat(16);
/** What a world's start reads beside its log (world_restore.rs SUPPORT and the header). */
const SUPPORT = ['world.json', 'facts.json', 'facts.courses', 'header', 'header.kinds', 'world.kinds', 'boot', 'bodies.json', 'births.json', 'entry.json', 'moves.json', 'stock.json', 'library', 'entries', 'hatches'];

const sh = (program, args, opt = {}) => spawnSync(program, args, { encoding: 'utf8', timeout: 600_000, maxBuffer: 1 << 28, ...opt });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const files = (root) => (existsSync(root) ? readdirSync(root, { recursive: true }).map(String).filter((f) => statSync(join(root, f)).isFile()).sort() : []);

/** `pond-village` as a release's placement publishes it (release.sh `republish`): the repository's facts and entry
 *  point, seeded with `kinds` as its entries by `bin`'s worldd and published by its `templates`. The catalogue folder. */
function published(d, bin, root, kinds) {
  const src = join(root, 'worlds/templates', NAME), support = join(d, 'support'), out = join(d, 'out');
  mkdirSync(support, { recursive: true });
  const [x, z] = JSON.parse(readFileSync(join(src, 'entry.json'), 'utf8')), m = (v) => (v + Math.sign(v) / 2) / 1000;
  let r = sh(join(bin, 'worldd'), ['seed', '--facts', join(src, 'facts.json'), '--souls', '0', '--at', `${m(x)},${m(z)}`, '--dir', support, '--entries', kinds]);
  assert.equal(r.status, 0, `seed: ${r.stderr}`);
  r = sh(join(bin, 'templates'), [join(src, 'facts.json'), out, '--name', NAME, '--support', support]);
  assert.equal(r.status, 0, `publish: ${r.stderr}`);
  return out;
}

/** The build the directory pins for the world, as its placement does: the hash of the worldd that serves it. */
function pinned(instance, env) {
  const pin = sh(join(BIN, 'supervisor'), ['pin', instance, `1220${createHash('sha256').update(readFileSync(join(BIN, 'worldd'))).digest('hex')}`], { env });
  assert.equal(pin.status, 0, `pin: ${pin.stdout}${pin.stderr}`);
}

/** The world served with its store and backup until what it ships has stopped changing, then killed as a lost machine is. */
async function servedAndLost(world, store, backup, env) {
  const child = spawn(join(BIN, 'worldd'), ['serve', '--dir', world, '--socket', join(world, '..', 's'), '--store', `folder:${store}`, '--machine', 'machine-a'],
    { env: { ...env, SOULS_BACKUP_SHIP_S: '1' }, stdio: ['ignore', 'pipe', 'pipe'] });
  let said = '', gone = null;
  child.stdout.on('data', (b) => (said += b));
  child.stderr.on('data', (b) => (said += b));
  child.on('exit', (code, signal) => (gone = `${code ?? signal}`));
  try {
    const end = Date.now() + 180_000;
    let last = '', still = 0;
    while (still < 6) {
      assert.equal(gone, null, `the world stopped (${gone}):\n${said}`);
      assert.ok(Date.now() < end, `its stores never settled in 180 s:\n${said}`);
      await sleep(1_000);
      const now = [...files(store), ...files(backup)].map((f) => f).join('\n');
      const ready = /listening/.test(said) && files(backup).some((f) => /\/facts$/.test(f));
      still = ready && now === last ? still + 1 : 0;
      last = now;
    }
  } finally {
    child.kill('SIGKILL');
    while (gone === null) await sleep(50);
  }
  return said;
}

/** `world-restore.sh` of the world from the bucket, the catalogue being `templates`. */
function restore(d, name, instance, templates, store, env, given = null) {
  const root = join(d, name), [lineage, zone, counter] = instance.split('-');
  mkdirSync(join(root, 'directory'), { recursive: true });
  mkdirSync(join(root, 'worlds'));
  writeFileSync(join(root, 'directory/world-list'), JSON.stringify({ worlds: [{ name: SLUG, lineage, zone: `${zone}:${counter}`, creator: CREATOR, template: NAME }] }));
  const how = given ? ['--instance', instance, '--support', given] : ['--worldd', join(BIN, 'worldd'), '--templates', templates];
  const r = sh('bash', [join(V2, 'tools/ops/world-restore.sh'), SLUG, '--to', root, '--store', `folder:${store}`, ...how, '--ops', join(BIN, 'ops')], { env });
  return { r, to: join(root, 'worlds', instance), left: readdirSync(join(root, 'worlds')) };
}

/** Whether the folder starts as a drill copy (no store): `worldd serve` until it listens, then stopped; else what it said. */
async function starts(dir, env) {
  const child = spawn(join(BIN, 'worldd'), ['serve', '--dir', dir, '--socket', join(dir, '..', 's')], { env, stdio: ['ignore', 'pipe', 'pipe'] });
  let said = '', gone = null;
  child.stdout.on('data', (b) => (said += b));
  child.stderr.on('data', (b) => (said += b));
  child.on('exit', (code, signal) => (gone = `${code ?? signal}`));
  const end = Date.now() + 120_000;
  while (gone === null && !/listening/.test(said) && Date.now() < end) await sleep(200);
  const ok = gone === null && /listening/.test(said);
  child.kill('SIGKILL');
  while (gone === null) await sleep(50);
  return { ok, said };
}

/** The world's facts and support, file by file, as bytes. */
function support(dir) {
  const out = {};
  for (const n of SUPPORT) {
    const p = join(dir, n);
    if (!existsSync(p)) continue;
    if (statSync(p).isFile()) out[n] = readFileSync(p).toString('base64');
    else for (const f of files(p)) out[`${n}/${f}`] = readFileSync(join(p, f)).toString('base64');
  }
  return out;
}

test('a world made from pond-village before a release comes back from its backup after it, with its own support', async () => {
  for (const [b, p] of [[BIN, 'worldd'], [BIN, 'templates'], [BIN, 'ops'], [BIN, 'supervisor'], [MADE_BIN, 'worldd'], [MADE_BIN, 'templates']]) {
    assert.ok(existsSync(join(b, p)), `${join(b, p)}: cargo build -p worldd -p templates -p ops -p supervisor first`);
  }
  const d = mkdtempSync(join(tmpdir(), 'rar-'));
  try {
    // The release before: its own checkout's kinds, or this one's with a kind fewer (one the template's facts do not use).
    let kindsBefore = MADE_ROOT && join(MADE_ROOT, 'content/kinds');
    if (!kindsBefore) {
      kindsBefore = join(d, 'kinds-before');
      cpSync(join(ROOT, 'content/kinds'), kindsBefore, { recursive: true });
      rmSync(join(kindsBefore, 'signage/lit_sign.json'));
    }
    const before = published(join(d, 'before'), MADE_BIN, MADE_ROOT ?? ROOT, kindsBefore);
    const world = join(d, 'w');
    const fork = sh(join(MADE_BIN, 'worldd'), ['fork', '--from', join(before, NAME, 'ckpt'), '--template', join(before, NAME), '--to', world, '--through', CREATOR, '--scope', SCOPE]);
    assert.equal(fork.status, 0, `fork: ${fork.stderr}`);
    const instance = JSON.parse(readFileSync(join(world, 'world.json'), 'utf8')).name;

    const machine = join(d, 'machine'), store = join(machine, 'directory'), backup = join(d, 'backup'), key = join(d, 'backup.key');
    writeFileSync(key, 'a test passphrase, never production\'s\n');
    const env = { PATH: process.env.PATH, HOME: d, TMPDIR: d, SOULS_BACKUP_URL: `folder:${backup}`, SOULS_BACKUP_KEY_FILE: key };
    pinned(instance, { ...env, WORLDS_ROOT: machine });
    const said = await servedAndLost(world, store, backup, env);
    const own = support(world);
    assert.ok(Object.keys(own).some((f) => f.startsWith('entries/')) && own.boot && own['facts.json'], 'the lost world had facts, a boot and entries');
    console.log(`shipped: ${files(backup).length} objects of its stores, ${files(store).length} of its log; the world said:\n${said.split('\n').filter((l) => /^(shipping|fork|kinds)|backup/.test(l)).join('\n')}\nits stores in the bucket: ${files(backup).map((f) => f.split('/').pop()).join(' ')}`);

    // The next release: the same template made again with its own kinds, the only one the catalogue holds.
    const after = published(join(d, 'after'), BIN, ROOT, join(ROOT, 'content/kinds'));
    assert.notEqual(readFileSync(join(after, NAME, 'boot')).toString('base64'), readFileSync(join(before, NAME, 'boot')).toString('base64'), 'the release changed the template\'s kinds');

    const back = restore(d, 'restored', instance, after, store, env);
    console.log(`world-restore.sh, the catalogue holding the new template only: exit ${back.r.status}\n${back.r.stdout}${back.r.stderr}`);
    assert.equal(back.r.status, 0, 'the restore succeeds');
    const up = await starts(back.to, env);
    console.log(`the restored world's start: ${up.ok ? 'listening' : `refused\n${up.said}`}`);
    assert.ok(up.ok, `the restored world starts; it said:\n${up.said}`);
    assert.deepEqual(support(back.to), own, 'its facts and support are the lost world\'s, byte for byte');
    assert.match(back.r.stdout, /^support: the world's own, from its stores/m);

    // A world whose support never shipped (its last start was on a build from before this): the template's fork, checked.
    const bare = join(d, 'backup-bare');
    cpSync(backup, bare, { recursive: true });
    for (const f of files(bare).filter((f) => /\/support[^/]*$/.test(f))) rmSync(join(bare, f));
    const bareEnv = { ...env, SOULS_BACKUP_URL: `folder:${bare}` };
    const refused = restore(d, 'refused', instance, after, store, bareEnv);
    console.log(`the same with no support of its own in the bucket: exit ${refused.r.status}\n${refused.r.stdout}${refused.r.stderr}`);
    assert.equal(refused.r.status, 2, 'refused, not "restored"');
    assert.match(refused.r.stderr, /restore-support-mismatch/);
    assert.match(refused.r.stderr, /is not the one made-before was made from, and the bucket holds no support of its own that fits: nothing is restored/);
    assert.doesNotMatch(refused.r.stdout, /restored to/);
    assert.deepEqual(refused.left, [], 'nothing is left');
    // The way back by hand: the template as the world's release made it. Across two builds this build's worldd may
    // not fork the older template, so there it is reported and not required.
    const byHand = restore(d, 'by-hand', instance, before, store, bareEnv);
    console.log(`and with --templates naming the template its release made: exit ${byHand.r.status}\n${byHand.r.stdout}${byHand.r.stderr}`);
    if (byHand.r.status === 0 || !MADE_ROOT) {
      assert.equal(byHand.r.status, 0);
      const up2 = await starts(byHand.to, env);
      console.log(`its start: ${up2.ok ? 'listening' : `refused\n${up2.said}`}`);
      assert.ok(up2.ok, `it starts; it said:\n${up2.said}`);
      assert.deepEqual(support(byHand.to), own, 'the same bytes');
    }
    // The other way by hand: a support folder forked from that template by the release that made the world.
    const given = join(d, 'given');
    const f2 = sh(join(MADE_BIN, 'worldd'), ['fork', '--from', join(before, NAME, 'ckpt'), '--template', join(before, NAME), '--to', given, '--through', CREATOR, '--scope', instance.split('-')[0]]);
    assert.equal(f2.status, 0, `fork: ${f2.stderr}`);
    const bySupport = restore(d, 'by-support', instance, before, store, bareEnv, given);
    console.log(`and with --instance and --support, a fork of that template by the release that made the world: exit ${bySupport.r.status}\n${bySupport.r.stdout}${bySupport.r.stderr}`);
    assert.equal(bySupport.r.status, 0);
    const up3 = await starts(bySupport.to, env);
    console.log(`its start: ${up3.ok ? 'listening' : `refused\n${up3.said}`}`);
    assert.ok(up3.ok, `it starts; it said:\n${up3.said}`);
    assert.deepEqual(support(bySupport.to), own, 'the same bytes');
    // A support given by hand is the one used, also when the bucket holds the world's own.
    const forced = restore(d, 'forced', instance, before, store, env, given);
    console.log(`and --support given while the bucket holds the world's own: exit ${forced.r.status}\n${forced.r.stdout}${forced.r.stderr}`);
    assert.equal(forced.r.status, 0);
    assert.match(forced.r.stdout, /^support: .*\bboot\b/m);
    assert.doesNotMatch(forced.r.stdout, /^(store support|support: the world's own)/m);
    // The bucket holds a copy of the world's own support that does not fit it: here the support of the same world made
    // from the new template, shipped under the same name by its own `worldd serve`. It has files the right one lacks.
    const other = join(d, 'other'), otherMachine = join(d, 'other-machine'), otherBackup = join(d, 'other-backup');
    const f3 = sh(join(BIN, 'worldd'), ['fork', '--from', join(after, NAME, 'ckpt'), '--template', join(after, NAME), '--to', other, '--through', CREATOR, '--scope', instance.split('-')[0]]);
    assert.equal(f3.status, 0, `fork: ${f3.stderr}`);
    const otherEnv = { ...env, SOULS_BACKUP_URL: `folder:${otherBackup}` };
    pinned(instance, { ...otherEnv, WORLDS_ROOT: otherMachine });
    await servedAndLost(other, join(otherMachine, 'directory'), otherBackup, otherEnv);
    const extra = Object.keys(support(other)).filter((f) => !(f in own));
    assert.ok(extra.length > 0, 'the unfit support has a file the world\'s own lacks');
    const copy = files(otherBackup).find((f) => /\/support$/.test(f)), unfit = join(d, 'backup-unfit');
    assert.ok(copy && existsSync(join(backup, copy)), 'both worlds shipped their support under one name');
    cpSync(backup, unfit, { recursive: true });
    copyFileSync(join(otherBackup, copy), join(unfit, copy));
    const unfitEnv = { ...env, SOULS_BACKUP_URL: `folder:${unfit}` };
    const notUsed = /support: the bucket's copy of the world's own does not fit its facts and header \(.+\): not used/;
    // With no template at all, and with one that does not fit either: refused, and nothing of the copy is left.
    const none = join(d, 'no-templates');
    mkdirSync(none);
    for (const [name, templates] of [['unfit-alone', none], ['unfit-both', after]]) {
      const no = restore(d, name, instance, templates, store, unfitEnv);
      console.log(`${name}: the bucket's own copy does not fit: exit ${no.r.status}\n${no.r.stdout}${no.r.stderr}`);
      assert.equal(no.r.status, 2, 'refused, not "restored"');
      assert.match(no.r.stderr, notUsed);
      assert.match(no.r.stderr, /restore-support-mismatch/);
      assert.doesNotMatch(no.r.stdout, /restored to/);
      assert.deepEqual(no.left, [], 'nothing is left');
    }
    // With the template its release made: that fork is the support, and no file of the unfit copy is among it.
    if (byHand.r.status === 0) {
      const instead = restore(d, 'unfit-then-fork', instance, before, store, unfitEnv);
      console.log(`unfit-then-fork: exit ${instead.r.status}\n${instead.r.stdout}${instead.r.stderr}`);
      assert.equal(instead.r.status, 0);
      assert.match(instead.r.stdout, notUsed);
      const mixed = support(instead.to);
      assert.deepEqual(extra.filter((f) => f in mixed), [], 'no file of the unfit copy is left');
      const up4 = await starts(instead.to, env);
      console.log(`its start: ${up4.ok ? 'listening' : `refused\n${up4.said}`}`);
      assert.ok(up4.ok, `it starts; it said:\n${up4.said}`);
      assert.deepEqual(support(instead.to), own, 'the same bytes');
    }
    // No facts of the world's own in the bucket: nothing says which template it was made from, so no guess.
    const noFacts = join(d, 'backup-no-facts');
    cpSync(bare, noFacts, { recursive: true });
    for (const f of files(noFacts).filter((f) => /\/facts[^/]*$/.test(f))) rmSync(join(noFacts, f));
    const guess = restore(d, 'no-facts', instance, before, store, { ...env, SOULS_BACKUP_URL: `folder:${noFacts}` });
    console.log(`and with no facts of its own in the bucket, the right template: exit ${guess.r.status}\n${guess.r.stderr}`);
    assert.equal(guess.r.status, 2);
    assert.match(guess.r.stderr, /restore-no-facts/);
    assert.deepEqual(guess.left, [], 'nothing is left');
  } finally {
    rmSync(d, { recursive: true, force: true });
  }
});
