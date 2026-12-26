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
// Beside the newest support the bucket keeps every one the world has had, from which record of its log on each was in
// force. When the newest does not fit, or is from past the end of the log that is left, the one before it is taken.
//
// The second case is an imported world (seeded, not forked) that kept its own entry of a kind a release changed: the way
// `restore.md` gives for it ("An imported world") brings that entry back, and the bucket keeps the world's own support.
//
// Drives the built programs:   cargo build -p worldd -p templates -p ops -p supervisor && node --test tools/ops/restore-after-release.test.mjs
//   MADE_BIN, MADE_ROOT   an earlier release's built programs (worldd, templates) and its checkout: the world is then
//                         made by that release from its own template. Without them, "the release before" is this
//                         build with one kind fewer in its library.
//   RESTORE_V2, RESTORE_BIN   another checkout's v2/ and its programs to serve and restore with (a control).
//
// The third case kills `ops world-restore` while it reads the log, the facts and the support: each time its folder is
// refused by name, as a support, as a world to start and as a folder to restore into, and the refusal says whether the
// restore still runs, or a world runs or has run in it.
//
// The drill (`DRILL`, at the end of this file; .github/workflows/restore-drill.yml): the same for each template a person
// can make a world from, made by releases as they were published, with a Soul that walks in it before and after:
//   DRILL='empty pond-village' DRILL_RELEASES='0.196=<its checkout, built>' node --test --test-name-pattern='^drill:' <this file>
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { createCipheriv, createDecipheriv, createHash, pbkdf2Sync, randomBytes } from 'node:crypto';
import { closeSync, constants, copyFileSync, cpSync, existsSync, mkdirSync, mkdtempSync, openSync, readFileSync, readdirSync, renameSync, rmSync, statSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { PARTS } from './archive-data.mjs';

const HERE_V2 = resolve(import.meta.dirname, '../..');
const V2 = process.env.RESTORE_V2 ? resolve(process.env.RESTORE_V2) : HERE_V2;
const BIN = process.env.RESTORE_BIN ? resolve(process.env.RESTORE_BIN)
  : join(process.env.CARGO_TARGET_DIR ? resolve(HERE_V2, process.env.CARGO_TARGET_DIR) : join(HERE_V2, 'target'), 'debug');
const ROOT = resolve(V2, '..');
const MADE_BIN = process.env.MADE_BIN ? resolve(process.env.MADE_BIN) : BIN;
const MADE_ROOT = process.env.MADE_ROOT ? resolve(process.env.MADE_ROOT) : null;
const NAME = 'pond-village', SLUG = 'made-before', CREATOR = `${'ab'.repeat(16)}:1`, SCOPE = 'cd'.repeat(16);
/** What a world's start reads beside its log (world_restore.rs SUPPORT and the header): every part but the log's own. */
const SUPPORT = PARTS.filter((n) => !['log.text', 'log.cut', 'checkpoints'].includes(n));

const sh = (program, args, opt = {}) => spawnSync(program, args, { encoding: 'utf8', timeout: 600_000, maxBuffer: 1 << 28, ...opt });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
/** Every file under `root`; one a running world has renamed since the listing is passed over. */
const files = (root) => (existsSync(root) ? readdirSync(root, { recursive: true }).map(String).filter((f) => statSync(join(root, f), { throwIfNoEntry: false })?.isFile()).sort() : []);

/** `facts` seeded in `to` by `bin`'s worldd, with `kinds` as its entries and the entry point of the template in `src`. */
function seeded(bin, src, facts, to, kinds) {
  const [x, z] = JSON.parse(readFileSync(join(src, 'entry.json'), 'utf8')), m = (v) => (v + Math.sign(v) / 2) / 1000;
  const r = sh(join(bin, 'worldd'), ['seed', '--facts', facts, '--souls', '0', '--at', `${m(x)},${m(z)}`, '--dir', to, '--entries', kinds]);
  assert.equal(r.status, 0, `seed: ${r.stderr}`);
  return to;
}

/** A template as a release's placement publishes it (release.sh `republish`): the facts and entry point in `root`, its
 *  checkout, seeded with `kinds` as its entries by `bin`'s worldd and published by its `templates`. The catalogue folder. */
function published(d, bin, root, kinds, name = NAME) {
  const src = source(root, name), support = join(d, 'support'), out = join(d, 'out');
  mkdirSync(support, { recursive: true });
  seeded(bin, src, join(src, 'facts.json'), support, kinds);
  const r = sh(join(bin, 'templates'), [join(src, 'facts.json'), out, '--name', name, '--support', support]);
  assert.equal(r.status, 0, `publish: ${r.stderr}`);
  return out;
}

/** The facts and entry point `root`'s checkout has of a template: its folder, or what its genesis gives (#9562). */
const ENTRY = { 'eden-2026': [74_000, -1_000], 'mars-camp': [0, 0] }, MAP = { 'eden-2026': 'eden', 'mars-camp': 'mars' };
function source(root, name) {
  const own = join(root, 'worlds/templates', name), to = join(root, '.local/restore-drill', name);
  if (existsSync(join(own, 'facts.json'))) return own;
  if (existsSync(join(to, 'entry.json'))) return to;
  mkdirSync(to, { recursive: true });
  const r = sh('node', ['v2/tools/import-eden/export/export.ts', '--template', `worlds/templates/${name}.json`, '--map', `content/worlds/${MAP[name]}/map.json`, '--out', join(to, 'facts.json')], { cwd: root });
  assert.equal(r.status, 0, `export ${name}: ${r.stderr}`);
  writeFileSync(join(to, 'entry.json'), JSON.stringify(ENTRY[name]));
  return to;
}

/** The build the directory pins for the world, as its placement does: the hash of the worldd that serves it. */
const build = (program) => `1220${createHash('sha256').update(readFileSync(program)).digest('hex')}`;
function pinned(instance, env, program = join(BIN, 'worldd')) {
  const pin = sh(join(BIN, 'supervisor'), ['pin', instance, build(program)], { env });
  assert.equal(pin.status, 0, `pin: ${pin.stdout}${pin.stderr}`);
}

/** The world served with its store and backup until what it ships has stopped changing, then killed as a lost machine is. */
async function servedAndLost(world, store, backup, env, machine = 'machine-a') {
  const child = spawn(join(BIN, 'worldd'), ['serve', '--dir', world, '--socket', join(world, '..', 's'), '--store', `folder:${store}`, '--machine', machine],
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
function restore(d, name, instance, templates, store, env, given = null, { template = NAME, worldd = join(BIN, 'worldd') } = {}) {
  const root = join(d, name), [lineage, zone, counter] = instance.split('-');
  mkdirSync(join(root, 'directory'), { recursive: true });
  mkdirSync(join(root, 'worlds'));
  writeFileSync(join(root, 'directory/world-list'), JSON.stringify({ worlds: [{ name: SLUG, lineage, zone: `${zone}:${counter}`, creator: CREATOR, template }] }));
  const how = given ? ['--instance', instance, '--support', given] : ['--worldd', worldd, '--templates', templates];
  const r = sh('bash', [join(V2, 'tools/ops/world-restore.sh'), SLUG, '--to', root, '--store', `folder:${store}`, ...how, '--ops', join(BIN, 'ops')], { env });
  return { r, to: join(root, 'worlds', instance), left: readdirSync(join(root, 'worlds')) };
}

/** Whether the folder starts as a drill copy, by `restore.md`'s command in the shell that ran the restore (`env` names
 *  the bucket): `worldd serve` until it listens, then stopped; else what it said. */
async function starts(dir, env, serve = 0) {
  const child = spawn('env', ['-u', 'SOULS_BACKUP_URL', '-u', 'WORLDD_STORE', '-u', 'DIRECTORY_STORE_URL', join(BIN, 'worldd'), 'serve', '--dir', dir, '--socket', join(dir, '..', 's')], { env, stdio: ['ignore', 'pipe', 'pipe'] });
  let said = '', gone = null;
  child.stdout.on('data', (b) => (said += b));
  child.stderr.on('data', (b) => (said += b));
  child.on('exit', (code, signal) => (gone = `${code ?? signal}`));
  const end = Date.now() + 120_000;
  while (gone === null && !/listening/.test(said) && Date.now() < end) await sleep(200);
  if (serve) await sleep(serve);
  const ok = gone === null && /listening/.test(said);
  child.kill('SIGKILL');
  while (gone === null) await sleep(50);
  return { ok, said };
}

/** What the bucket holds of the world, in a new folder: `ops world-restore` with no `--from`. */
function fetched(d, name, instance, store, env) {
  const to = join(d, name), r = sh(join(BIN, 'ops'), ['world-restore', instance, '--to', to, '--store', `folder:${store}`], { env });
  console.log(`${name}: ops world-restore with no --from: exit ${r.status}\n${r.stdout}${r.stderr}`);
  assert.equal(r.status, 0);
  assert.match(r.stdout, /^support: the world's own, from its stores/m);
  return to;
}

/** A copy in the bucket as the shipper seals it (`Key` in `directoryd`'s `backup.rs`), for the key of its object. */
const PASS = 'a test passphrase, never production\'s', secret = () => pbkdf2Sync(PASS, 'souls/backup/1', 100_000, 32, 'sha256');
function opened(bytes, key) {
  const c = createDecipheriv('aes-256-gcm', secret(), bytes.subarray(4, 16)).setAAD(Buffer.from(key)).setAuthTag(bytes.subarray(-16));
  return Buffer.concat([c.update(bytes.subarray(16, -16)), c.final()]);
}
function sealed(plain, key) {
  const nonce = randomBytes(12), c = createCipheriv('aes-256-gcm', secret(), nonce).setAAD(Buffer.from(key));
  return Buffer.concat([Buffer.from('SB1\n'), nonce, c.update(plain), c.final(), c.getAuthTag()]);
}
/** A copy's files (`pack` in `backup.rs`), as [`support`] gives a folder's. */
function unpacked(plain) {
  const out = {};
  for (let i = 0; i < plain.length;) {
    const n = plain.readUInt32BE(i), at = i + 12 + n, end = at + Number(plain.readBigUInt64BE(i + 4 + n));
    out[plain.subarray(i + 4, i + 4 + n).toString()] = plain.subarray(at, end).toString('base64');
    i = end;
  }
  return out;
}
const u32 = (n) => { const b = Buffer.alloc(4); b.writeUInt32BE(n); return b; };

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
    for (const f of files(bare).filter((f) => /\/support([^/]*$|s\/)/.test(f))) rmSync(join(bare, f));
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
    const unfitEnv = { ...env, SOULS_BACKUP_URL: `folder:${unfit}` }, none = join(d, 'no-templates');
    mkdirSync(none);
    // Beside it lies the one the world started with, kept under where in its log it came into force: that one is taken.
    const kept = restore(d, 'unfit-then-kept', instance, none, store, unfitEnv);
    console.log(`the newest copy does not fit, the one kept beside it does: exit ${kept.r.status}\n${kept.r.stdout}${kept.r.stderr}`);
    assert.equal(kept.r.status, 0);
    assert.match(kept.r.stdout, /^support: the bucket's copy of the world's own does not fit its facts and header \(.+\): not used: its newest copy, not the same as the one in force from record \d+ of claim 1, [0-9a-f]{12}$/m);
    assert.match(kept.r.stdout, /^support: the world's own, from its stores: the one in force from record \d+ of claim 1, [0-9a-f]{12}; none taken from --from$/m);
    assert.deepEqual(support(kept.to), own, 'the same bytes, and no file of the unfit copy');
    // And with none kept beside it, as a program from before that leaves the bucket.
    for (const f of files(unfit).filter((f) => /\/supports\//.test(f))) rmSync(join(unfit, f));
    const notUsed = /support: the bucket's copy of the world's own does not fit its facts and header \(.+\): not used/;
    // With no template at all, and with one that does not fit either: refused, and nothing of the copy is left.
    for (const [name, templates, why] of [['unfit-alone', none, 'there is no fork of pond-village to use instead'], ['unfit-both', after, `the pond-village in ${after} is not the one made-before was made from`]]) {
      const no = restore(d, name, instance, templates, store, unfitEnv);
      console.log(`${name}: the bucket's own copy does not fit: exit ${no.r.status}\n${no.r.stdout}${no.r.stderr}`);
      assert.equal(no.r.status, 2, 'refused, not "restored"');
      assert.match(no.r.stderr, notUsed);
      assert.match(no.r.stderr, /restore-support-mismatch/);
      const next = `${why}, and the bucket holds no support of its own that fits: nothing is restored. Give its support by hand: a fork of pond-village as its release made it`;
      assert.ok(no.r.stderr.includes(next), `the refusal says why and what to do next: ${next}`);
      assert.match(no.r.stderr, /does not fit either, the world's facts or header in the bucket are what is wrong$/m);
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

test('an imported world that kept an entry of its own comes back with it, and the bucket keeps the right support', async () => {
  const d = mkdtempSync(join(tmpdir(), 'rai-'));
  try {
    // The world: the repository's facts seeded, as an imported world is. The next release's library then has a bench with
    // one place where the world's has two, a change the world does not take.
    const src = join(ROOT, 'worlds/templates', NAME), kinds = join(ROOT, 'content/kinds'), next = join(d, 'kinds-next');
    cpSync(kinds, next, { recursive: true });
    const bench = JSON.parse(readFileSync(join(next, 'seating/bench.json'), 'utf8'));
    delete bench.slots.right;
    writeFileSync(join(next, 'seating/bench.json'), JSON.stringify(bench));
    const world = seeded(BIN, src, join(src, 'facts.json'), join(d, 'w'), kinds);
    const plan = sh(join(BIN, 'worldd'), ['entries', 'plan', '--dir', world, '--kinds', next]);
    console.log(`the next release, offered to the world: exit ${plan.status}\n${plan.stdout}${plan.stderr}`);
    assert.match(plan.stdout, /^kept: entries\.slot-removed: .*eden:bench: slot right is gone/m, 'the world keeps its own bench');
    // What a release's stage then leaves in its folder: which kinds it holds, and why.
    writeFileSync(join(world, 'entries.held'), '{"held":[{"kind":"eden:bench","why":"entries.slot-removed: slot right is gone"}],"pinned":0}\n');

    const instance = JSON.parse(readFileSync(join(world, 'world.json'), 'utf8')).name;
    const machine = join(d, 'machine'), store = join(machine, 'directory'), backup = join(d, 'backup'), key = join(d, 'backup.key');
    writeFileSync(key, 'a test passphrase, never production\'s\n');
    const env = { PATH: process.env.PATH, HOME: d, TMPDIR: d, SOULS_BACKUP_URL: `folder:${backup}`, SOULS_BACKUP_KEY_FILE: key };
    pinned(instance, { ...env, WORLDS_ROOT: machine });
    await servedAndLost(world, store, backup, env);
    const own = support(world);
    const entries = (dir) => Object.fromEntries(Object.entries(support(dir)).filter(([f]) => f.startsWith('entries/')));
    const differing = (a, b) => [...new Set([...Object.keys(a), ...Object.keys(b)])].filter((f) => a[f] !== b[f]);
    assert.ok(Object.keys(entries(world)).length > 100, 'the lost world had its entries');

    // A release changed its entries, and the machine was lost before the first piece of the log after that was off it: the
    // log in the store ends before that support came into force. The one before it is the world's, and is taken.
    const late = join(d, 'late-backup'), [first] = files(backup).filter((f) => /\/supports\//.test(f));
    cpSync(backup, late, { recursive: true });
    const newest = first.replace(/\/supports\/.*/, '/support'), plain = opened(readFileSync(join(late, first)), first);
    const file = Buffer.from('entries/late.json'), text = Buffer.from('{"format":"souls-entry/1","kind":"eden:late"}');
    const later = Buffer.concat([plain, u32(file.length), file, u32(0), u32(text.length), text]);
    const after = first.replace(/[^/]*$/, `${'2'.padStart(20, '0')}-${'9000000'.padStart(20, '0')}-${createHash('sha256').update(later).digest('hex')}`);
    for (const f of [newest, after]) writeFileSync(join(late, f), sealed(later, f));
    const lateEnv = { ...env, SOULS_BACKUP_URL: `folder:${late}` };
    const passed = (dir) => sh(join(BIN, 'ops'), ['world-restore', instance, '--to', dir, '--store', `folder:${store}`], { env: lateEnv });
    const early = passed(join(d, 'late-early'));
    console.log(`the newest support is from past the end of the log: exit ${early.status}\n${early.stdout}${early.stderr}`);
    assert.equal(early.status, 0);
    for (const which of ['the one in force from record 9000000 of claim 2, [0-9a-f]{12}', 'its newest copy']) {
      assert.match(early.stdout, new RegExp(`^support: the bucket's copy of the world's own is in force only past the end of the log restored \\(\\d+ records\\): not used: ${which}$`, 'm'));
    }
    assert.match(early.stdout, /^support: the world's own, from its stores: the one in force from record \d+ of claim 1, [0-9a-f]{12}; none taken from --from$/m);
    assert.deepEqual(differing(support(join(d, 'late-early')), own), []);
    // With that one damaged, the later one is better than none: it is taken, and the line says what it is.
    writeFileSync(join(late, first), readFileSync(join(late, first)).subarray(0, 1_000));
    const rather = passed(join(d, 'late-rather'));
    console.log(`and the one before it does not open: exit ${rather.status}\n${rather.stdout}${rather.stderr}`);
    assert.equal(rather.status, 0);
    assert.match(rather.stdout, /^support: the bucket's copy of the world's own does not open \(backup-sealed: .+\): not used: the one in force from record \d+ of claim 1, /m);
    assert.match(rather.stdout, /^support: the world's own, from its stores: the one in force from record 9000000 of claim 2, [0-9a-f]{12}, from past the end of the log restored: no earlier one fits; /m);
    assert.deepEqual(differing(support(join(d, 'late-rather')), own), ['entries/late.json']);

    // The way in restore.md: what the bucket holds, then the restore with that support. It is the lost world's.
    const scratch = fetched(d, 'scratch', instance, store, env);
    assert.deepEqual(differing(support(scratch), own), [], 'the first run brings the world\'s own support, byte for byte');
    const back = restore(d, 'restored', instance, null, store, env, scratch);
    console.log(`world-restore.sh --support <scratch>: exit ${back.r.status}\n${back.r.stdout}${back.r.stderr}`);
    assert.equal(back.r.status, 0);
    assert.deepEqual(differing(support(back.to), own), [], 'and so has the restored world');

    // A drill copy, in a shell that names the store and the bucket: it sends nothing to either, and says so.
    const sent = () => [store, backup].map((r) => files(r).map((f) => [f, createHash('sha256').update(readFileSync(join(r, f))).digest('hex')]));
    const before = sent();
    const drill = restore(d, 'drill', instance, null, store, env, scratch);
    assert.equal(drill.r.status, 0, drill.r.stderr);
    const up = await starts(drill.to, { ...env, SOULS_BACKUP_SHIP_S: '1', WORLDD_STORE: `folder:${store}` }, 3_000);
    console.log(`a drill copy: ${up.ok ? 'listening' : 'refused'}\n${up.said}`);
    assert.ok(up.ok, 'the drill copy starts');
    assert.match(up.said, /^worldd: backup: no bucket \(SOULS_BACKUP_URL is not set\); its stores are not shipped$/m);
    assert.doesNotMatch(up.said, /^shipping: epoch/m);
    assert.deepEqual(sent(), before, 'and nothing in the store or the bucket has changed');

    // Started with its store, a restored world ships its support over the bucket's one copy.
    const servedAgain = async (name, from) => {
      const [s, b] = [join(d, `${name}-store`), join(d, `${name}-backup`)];
      cpSync(from.store, s, { recursive: true });
      cpSync(from.backup, b, { recursive: true });
      const e = { ...env, SOULS_BACKUP_URL: `folder:${b}` };
      await servedAndLost(from.world, s, b, e, 'machine-b');
      return { store: s, backup: b, env: e, holds: support(fetched(d, `${name}-holds`, instance, s, e)) };
    };
    const right = await servedAgain('right', { world: back.to, store, backup });
    assert.deepEqual(differing(right.holds, own), [], 'the bucket still holds the world\'s own support');

    // What restore.md said before: a seed of the bucket's facts. It is restored and it starts, with today's bench; the
    // bucket's own copy is then gone, and only the scratch folder brings the world's own back.
    const bySeed = restore(d, 'by-seed', instance, null, store, env, seeded(BIN, src, join(scratch, 'facts.json'), join(d, 'seed'), next));
    assert.equal(bySeed.r.status, 0, bySeed.r.stderr);
    const wrong = await servedAgain('wrong', { world: bySeed.to, store, backup });
    const lost = differing(wrong.holds, own).filter((f) => f.startsWith('entries/'));
    console.log(`with a seed instead, the bucket's entries that are no longer the world's own: ${lost.join(' ')}`);
    assert.equal(lost.length, 1, 'the seed put its own bench over the world\'s, in the bucket too');
    const again = restore(d, 'again', instance, null, wrong.store, wrong.env, scratch);
    assert.equal(again.r.status, 0, again.r.stderr);
    const mended = await servedAgain('mended', { world: again.to, store: wrong.store, backup: wrong.backup });
    assert.deepEqual(differing(mended.holds, own), [], 'the kept scratch folder brings the world\'s own back, in the bucket too');
  } finally {
    rmSync(d, { recursive: true, force: true });
  }
});

/** `ops world-restore` with no `--from` into `to`, killed while it waits for the object `file`: a named pipe stands in
 *  its place, so the restore stops there, however fast the machine is. `during` runs before the kill. */
async function cutOff(instance, to, store, env, file, during) {
  rmSync(file);
  assert.equal(sh('mkfifo', [file]).status, 0, 'a named pipe');
  const child = spawn(join(BIN, 'ops'), ['world-restore', instance, '--to', to, '--store', `folder:${store}`], { env, stdio: ['ignore', 'pipe', 'pipe'] });
  let said = '', gone = null, pipe = null;
  child.stdout.on('data', (b) => (said += b));
  child.stderr.on('data', (b) => (said += b));
  child.on('exit', (code, signal) => (gone = `${code ?? signal}`));
  // The pipe opens for writing only once the restore reads it.
  for (const end = Date.now() + 60_000; pipe === null && gone === null && Date.now() < end; await sleep(20)) {
    try { pipe = openSync(file, constants.O_WRONLY | constants.O_NONBLOCK); } catch (e) { if (e.code !== 'ENXIO') throw e; }
  }
  try {
    assert.ok(pipe !== null, `the restore reads ${file}; it ended (${gone}) and said:\n${said}`);
    during();
  } finally {
    child.kill('SIGKILL');
    while (gone === null) await sleep(20);
    if (pipe !== null) closeSync(pipe);
  }
}

test('a restore that was cut off is not taken for a restored world', async () => {
  const d = mkdtempSync(join(tmpdir(), 'rac-'));
  try {
    const src = join(ROOT, 'worlds/templates', NAME);
    const world = seeded(BIN, src, join(src, 'facts.json'), join(d, 'w'), join(ROOT, 'content/kinds'));
    const instance = JSON.parse(readFileSync(join(world, 'world.json'), 'utf8')).name;
    const machine = join(d, 'machine'), store = join(machine, 'directory'), backup = join(d, 'backup'), key = join(d, 'backup.key');
    writeFileSync(key, 'a test passphrase, never production\'s\n');
    const env = { PATH: process.env.PATH, HOME: d, TMPDIR: d, SOULS_BACKUP_URL: `folder:${backup}`, SOULS_BACKUP_KEY_FILE: key };
    pinned(instance, { ...env, WORLDS_ROOT: machine });
    await servedAndLost(world, store, backup, env);
    const own = support(world), held = () => [store, backup].map((r) => files(r).map((f) => [f, createHash('sha256').update(readFileSync(join(r, f))).digest('hex')]));
    const before = held(), one = (root, re) => files(root).find((f) => re.test(f));
    const seen = [];
    for (const [at, root, object] of [['log', store, one(store, /(^|\/)part\//)], ['facts', backup, one(backup, /\/facts$/)], ['support', backup, one(backup, /\/support$/)]]) {
      const s = join(d, `${at}-store`), b = join(d, `${at}-backup`), to = join(d, `cut-${at}`);
      cpSync(store, s, { recursive: true });
      cpSync(backup, b, { recursive: true });
      const refusal = (how) => new RegExp(`restore-unfinished: ${to}: ${how}`);
      const off = 'a restore into this folder was cut off, so it may lack files';
      const cut = `${off}\\. Restore again into a new, empty folder, and leave this one as it is until the world runs from the new one`;
      const start = () => sh(join(BIN, 'worldd'), ['serve', '--dir', to, '--socket', join(d, 's'), '--store', `folder:${store}`, '--machine', 'machine-b'], { env: { ...env, SOULS_BACKUP_SHIP_S: '1' }, timeout: 20_000 });
      await cutOff(instance, to, s, { ...env, SOULS_BACKUP_URL: `folder:${b}` }, join(root === store ? s : b, object), () => {
        const early = start();
        assert.equal(early.status, 1);
        assert.match(early.stderr, refusal('a restore is writing into this folder now\\. Wait for it to end'));
      });
      const has = files(to);
      seen.push(has.length);
      console.log(`killed at the ${at}: ${has.length} files: ${has.slice(0, 12).join(' ')}`);
      assert.ok(!has.some((f) => f.startsWith('entries/')), 'the folder lacks the support');

      // As the support of a restore, as a world to start with the store and the bucket, and as a folder to restore into.
      const step2 = restore(d, `restored-${at}`, instance, null, store, env, to);
      console.log(`step 2 with it: exit ${step2.r.status}\n${step2.r.stdout}${step2.r.stderr}`);
      assert.notEqual(step2.r.status, 0, 'refused, not "restored"');
      assert.match(step2.r.stderr, refusal(cut));
      assert.deepEqual(step2.left, [], 'nothing is left');
      const up = start();
      console.log(`its start: ${up.status}\n${up.stderr.split('\n').slice(0, 3).join('\n')}`);
      assert.equal(up.status, 1, 'it does not start');
      assert.match(up.stderr, refusal(cut));
      const into = () => sh(join(BIN, 'ops'), ['world-restore', instance, '--to', to, '--store', `folder:${store}`], { env });
      const again = into();
      assert.notEqual(again.status, 0);
      assert.match(again.stderr, refusal(cut));
      assert.deepEqual(files(to), has, 'and it is as it was');
      assert.deepEqual(held(), before, 'nothing went to the store or the bucket');

      // Again, into a new folder: whole.
      const whole = support(fetched(d, `new-${at}`, instance, store, env));
      assert.deepEqual(Object.keys({ ...whole, ...own }).filter((f) => whole[f] !== own[f]), [], 'the world\'s own support');
      assert.ok(!existsSync(join(d, `new-${at}`, 'restore-unfinished')), 'and no mark');
      if (at !== 'support') continue;

      // A `worldd` from before the mark starts it: here this one, with the mark away. The refusal then says so.
      const mark = join(to, 'restore-unfinished'), text = readFileSync(mark);
      rmSync(mark);
      const older = spawn(join(BIN, 'worldd'), ['serve', '--dir', to, '--socket', join(d, 's')], { env: { PATH: process.env.PATH, HOME: d, TMPDIR: d }, stdio: ['ignore', 'pipe', 'pipe'] });
      let said = '', gone = false;
      older.on('exit', () => (gone = true));
      older.stdout.on('data', (b) => (said += b));
      older.stderr.on('data', (b) => (said += b));
      for (const end = Date.now() + 60_000; !gone && !/listening/.test(said) && Date.now() < end;) await sleep(50);
      writeFileSync(mark, text);
      const during = into();
      older.kill('SIGKILL');
      while (!gone) await sleep(20);
      assert.match(said, /listening/, 'the world runs in it');
      const lived = files(to);
      // A folder a world has run in is never said to be of use only until the next one runs.
      const keep = 'Keep this folder: it may hold hours that are nowhere else\\. Move what is in it aside only when somebody has compared the two';
      assert.match(during.stderr, refusal(`${off}, and a world is running in it\\. Stop that world, so that it ships its last hours, and then restore into a new, empty folder\\. ${keep}`));
      const after = into();
      console.log(`after a world ran in it:\n${after.stderr}`);
      assert.match(after.stderr, refusal(`${off}, and a world seems to have run in it since \\(no restore writes .*health\\.json.*\\)\\. Restore again into a new, empty folder\\. ${keep}`));
      assert.deepEqual(files(to), lived, 'and it is as it was');
    }
    assert.ok(seen[0] < seen[1] && seen[1] < seen[2], `three points, each later: ${seen}`);
  } finally {
    rmSync(d, { recursive: true, force: true });
  }
});

test('a restore whose stage was moved aside leaves the next one\'s alone', () => {
  const d = mkdtempSync(join(tmpdir(), 'rms-'));
  try {
    const instance = `${'1a'.repeat(16)}-${'2b'.repeat(16)}-0`, support = join(d, 'support');
    mkdirSync(support);
    for (const code of [1, 0]) {
      // `ops` of the first restore: while it runs its stage is moved aside, and another restore begins at its place.
      const root = join(d, `root-${code}`), stage = join(root, 'worlds', `.restoring-${instance}`), ops = join(d, `ops-${code}`);
      writeFileSync(ops, `#!/bin/sh\nmkdir -p '${stage}' && touch '${stage}/restore-unfinished' && mv '${stage}' '${stage}.cut-off'\nmkdir '${stage}' && touch '${stage}/restore-unfinished' '${stage}/facts.json'\nexit ${code}\n`, { mode: 0o755 });
      const r = sh('bash', [join(V2, 'tools/ops/world-restore.sh'), SLUG, '--to', root, '--store', `folder:${d}`, '--instance', instance, '--support', support, '--ops', ops], { env: { PATH: process.env.PATH, HOME: d, TMPDIR: d } });
      console.log(`its ops exits ${code}: ${r.status}\n${r.stdout}${r.stderr}`);
      assert.notEqual(r.status, 0);
      assert.match(r.stderr, code ? /ops world-restore refused/ : /is another restore's by now/);
      assert.deepEqual(files(stage), ['facts.json', 'restore-unfinished'], 'the next one\'s files and mark are there');
      assert.ok(!existsSync(join(root, 'worlds', instance)), 'and it is not taken for a restored world');
    }
  } finally {
    rmSync(d, { recursive: true, force: true });
  }
});

// The drill (#9580), one case for each template in `DRILL` ("empty pond-village"). `DRILL_RELEASES` names the releases a
// world is made at, each with its checkout and its programs built there: "0.196=/path 0.197=/path". Folders stand for
// the store and the bucket. For each release
//   A  a world made there moves to this build as a release moves a sleeper (`entries stage`, `deploy --leave-asleep`),
//      starts, a Soul walks, and the machine is lost. It comes back from the store and the bucket with no template.
//   C  one that this build never started, made at a release that shipped no support: refused, with the reason and nothing
//      left. It comes back with the template its release published, and with none after `ops support-ship`.
// and once B, a world made by this build that a release gives a kind more, lost before its next start and lost after it.
// In `pond-village` the creator has defined a kind of its own and placed two things of it.
// Each time a world comes back its facts, its world.json and its support are the lost ones byte for byte; the records of
// its log are the lost ones, to past the last walk, and give the same state (tests/first_walk.rs, `drill_`); it starts,
// and the Soul walks the same way again.
const words = (name) => (process.env[name] ?? '').split(/\s+/).filter(Boolean);
const RELEASES = words('DRILL_RELEASES').map((x) => x.split('=')).map(([release, root]) => ({ release, root: resolve(root), bin: join(resolve(root), 'v2/target/debug') }));
const NO_SUPPORT = /the bucket holds no support of made-before's own/;

/** One case of `worldd`'s first_walk tests, by name, told of a world by `env`: what it printed. */
async function rust(name, env) {
  const child = spawn('cargo', ['test', '-p', 'worldd', '--test', 'first_walk', '--locked', '--quiet', '--', '--ignored', '--exact', name, '--nocapture'], { cwd: V2, env: { ...process.env, ...env }, stdio: ['ignore', 'pipe', 'pipe'] });
  let said = '';
  child.stdout.on('data', (b) => (said += b));
  child.stderr.on('data', (b) => (said += b));
  const code = await new Promise((r) => child.on('close', r));
  assert.ok(code === 0 && /1 passed/.test(said), `${name}: exit ${code}\n${said}`);
  return said;
}

/** A machine in folders under `d`: its worlds, its builds, its store, its bucket. */
function machine(d) {
  const root = join(d, 'data'), store = join(root, 'directory'), backup = join(d, 'backup'), key = join(d, 'key');
  if (!existsSync(root)) {
    for (const p of ['worlds', 'builds', 'health', 'directory']) mkdirSync(join(root, p), { recursive: true });
    mkdirSync(join(d, 'fences'));
    writeFileSync(key, `${PASS}\n`);
  }
  const plain = { PATH: process.env.PATH, HOME: d, TMPDIR: d, WORLDS_ROOT: root, SOULS_ARCHIVE_FENCES: join(d, 'fences') };
  return { d, root, store, backup, plain, env: { ...plain, SOULS_BACKUP_URL: `folder:${backup}`, SOULS_BACKUP_KEY_FILE: key } };
}
const copied = (m, d) => (cpSync(m.d, d, { recursive: true }), machine(d));
/** The build in the machine's `builds/`, as a release stages it: its hash. */
function staged(m, program) {
  const h = build(program), to = join(m.root, 'builds', h);
  mkdirSync(to, { recursive: true });
  if (!existsSync(join(to, 'worldd'))) symlinkSync(program, join(to, 'worldd'));
  return h;
}

/** The world in `dir` served by `program`, with the machine's store and bucket when `m` is given, while `act` runs; then
 *  killed as a lost machine is, 15 s later when it ships: a record waits up to 10 s for its piece. */
async function serving(program, dir, m, act) {
  const env = m ? { ...m.env, SOULS_BACKUP_SHIP_S: '1' } : { PATH: process.env.PATH, HOME: tmpdir(), TMPDIR: tmpdir() }, socket = join(mkdtempSync(join(tmpdir(), 'rds-')), 's');
  const child = spawn(program, ['serve', '--dir', dir, '--socket', socket, ...(m ? ['--store', `folder:${m.store}`, '--machine', 'machine-a'] : [])], { env, stdio: ['ignore', 'pipe', 'pipe'] });
  let said = '', gone = null;
  child.stdout.on('data', (b) => (said += b));
  child.stderr.on('data', (b) => (said += b));
  child.on('exit', (code, signal) => (gone = `${code ?? signal}`));
  const until = async (what, done) => {
    for (const end = Date.now() + 300_000; !done(); await sleep(100)) {
      assert.equal(gone, null, `the world stopped (${gone}):\n${said}`);
      assert.ok(Date.now() < end, `${what}: not in 300 s:\n${said}`);
    }
  };
  try {
    await until('listening', () => /listening/.test(said));
    if (m) await until('its facts in the bucket', () => files(m.backup).some((f) => /\/facts$/.test(f)));
    const out = await act({ DRILL_WORLD: dir, DRILL_SOCKET: socket });
    if (m) await sleep(15_000);
    assert.equal(gone, null, `the world stopped (${gone}):\n${said}`);
    return out;
  } finally {
    child.kill('SIGKILL');
    while (gone === null) await sleep(20);
    rmSync(join(socket, '..'), { recursive: true, force: true });
  }
}

/** The machine's environment in which systemd's word is that every world sleeps. */
function asleep(m) {
  const bin = join(m.d, 'bin');
  mkdirSync(bin, { recursive: true });
  writeFileSync(join(bin, 'systemctl'), '#!/bin/sh\nprintf \'ActiveState=inactive\\nExecMainStatus=75\\n\'\n', { mode: 0o755 });
  return { ...m.plain, PATH: `${bin}:${process.env.PATH}` };
}

/** The world moved to `program` with `library` as a release moves one that sleeps: its entries staged, then `deploy`,
 *  which rehearses the build on a copy, pins it and gives the world the entries. systemd's word is that it sleeps. */
function moved(m, program, library) {
  const h = staged(m, program);
  const stage = sh(program, ['entries', 'stage', '--dir', m.dir, '--kinds', library], { env: m.plain });
  assert.equal(stage.status, 0, `entries stage: ${stage.stdout}${stage.stderr}`);
  const r = sh(join(BIN, 'deploy'), [m.instance, h, '--leave-asleep'], { env: asleep(m) });
  assert.equal(r.status, 0, `deploy: ${r.stdout}${r.stderr}`);
  assert.match(r.stdout, /^MovedAsleep$/m);
}

/** The Soul's walk round the entry point, `rounds` times: where it was at rest at each point of the last round, and how
 *  many records the log then had. */
const walking = (points, rounds) => async (env) => {
  const said = await rust('drill_a_soul_walks', { ...env, DRILL_TO: Array(rounds).fill(points).join(' ') });
  const rest = [...said.matchAll(/^at rest (-?\d+) (-?\d+) (-?\d+)$/gm)].map((x) => x.slice(1).map(Number));
  assert.equal(rest.length, 3 * rounds, said);
  return { rest: rest.slice(-3), records: said.match(/^records (\d+)$/m)[1] };
};

for (const name of words('DRILL')) test(`drill: a world made from ${name} comes back`, async () => {
  const d = mkdtempSync(join(tmpdir(), 'rdr-')), kinds = join(ROOT, 'content/kinds'), here = join(BIN, 'worldd');
  const none = join(d, 'none'), t0 = Date.now();
  mkdirSync(none);
  const step = (what) => console.log(`${String(Math.round((Date.now() - t0) / 1000)).padStart(5)} s  ${name}: ${what}`);
  try {
    const [x, z] = JSON.parse(readFileSync(join(source(ROOT, name), 'entry.json'), 'utf8')).map((v) => v / 1000);
    const points = [[4, 4], [-4, 2], [0, 3]].map(([a, b]) => `${x + a},${z + b}`).join(' ');

    /** A world made by New world on a machine whose release is `bin` from `root` with `library`: forked from the template
     *  as that release publishes it, pinned to its build, served by it with its store and bucket, and walked in. */
    const made = async (at, bin, root, library) => {
      const m = machine(join(d, at)), program = join(bin, 'worldd'), tmp = join(m.d, 'new');
      m.catalogue = published(join(d, `${at}-template`), bin, root, library, name);
      const fork = sh(program, ['fork', '--from', join(m.catalogue, name, 'ckpt'), '--template', join(m.catalogue, name), '--to', tmp, '--through', CREATOR, '--scope', SCOPE]);
      assert.equal(fork.status, 0, `fork: ${fork.stderr}`);
      m.instance = JSON.parse(readFileSync(join(tmp, 'world.json'), 'utf8')).name;
      m.dir = join(m.root, 'worlds', m.instance);
      renameSync(tmp, m.dir);
      const [lineage, zone, counter] = m.instance.split('-');
      writeFileSync(join(m.store, 'world-list'), JSON.stringify({ worlds: [{ name: SLUG, label: SLUG, template: name, lineage, zone: `${zone}:${counter}`, creator: CREATOR, made: 0 }] }));
      staged(m, program);
      pinned(m.instance, m.env, program);
      m.walk = await serving(program, m.dir, m, async (env) => {
        if (name === 'pond-village') await rust('drill_the_creator_places_its_own_kind', { ...env, DRILL_CREATOR: CREATOR, DRILL_NAME: SLUG, DRILL_STORE: m.store, DRILL_AT: `${x - 6},${z - 6}` });
        return walking(points, 2)(env);
      });
      return m;
    };
    const again = (m, at) => ({ ...copied(m, join(d, at)), instance: m.instance, dir: join(d, at, 'data/worlds', m.instance), catalogue: m.catalogue, walk: m.walk });

    /** The machine lost: the world's folder is gone from it, and kept aside only to compare with. */
    const lost = (m) => { m.lost = join(m.d, 'lost'); renameSync(m.dir, m.lost); m.own = support(m.lost); };
    /** The restored world is the lost one, and lives: `program` starts it as a drill copy and the Soul walks as before. A
     *  fork made again from its template (`forked`) has the two files each start writes only once it has started. */
    const same = async (m, back, what, program = here, own = m.own, forked = false) => {
      assert.equal(back.r.status, 0, `${what}: ${back.r.stdout}${back.r.stderr}`);
      const differ = (is, but = []) => [...new Set([...Object.keys(is), ...Object.keys(own)])].filter((f) => is[f] !== own[f] && !but.includes(f));
      assert.deepEqual(differ(support(back.to), forked ? ['facts.courses', 'world.kinds'] : []), [], `${what}: its facts, world.json and support, byte for byte`);
      const state = await rust('drill_the_restored_state_is_the_lost_one', { DRILL_LOST: m.lost, DRILL_WORLD: back.to, DRILL_RECORDS: m.walk.records });
      const { rest } = await serving(program, back.to, null, walking(points, 1));
      if (forked) assert.deepEqual(differ(support(back.to)), [], `${what}: all of them byte for byte once it has started`);
      const off = rest.map((p, i) => Math.max(...p.map((v, k) => Math.abs(v - m.walk.rest[i][k]))) / 1000);
      assert.ok(Math.max(...off) <= 50, `${what}: at rest ${off.map((v) => v.toFixed(1)).join(', ')} mm from where it was`);
      step(`${what}: ${Object.keys(own).length} files, ${state.match(/^records .*$/m)[0]}; walked again, at rest within ${Math.max(...off).toFixed(1)} mm`);
    };
    const back = (m, at, templates = none, worldd = here) => restore(m.d, at, m.instance, templates, m.store, m.env, null, { template: name, worldd });
    const OWN = /^support: the world's own, from its stores/m;

    for (const { release, root, bin } of RELEASES) {
      const was = await made(release, bin, root, join(root, 'content/kinds')), old = join(bin, 'worldd');
      const shipped = files(was.backup).some((f) => /\/support$/.test(f));
      step(`made at ${release}, which ships ${shipped ? 'its' : 'no'} support; ${files(was.dir).length} files`);

      const a = again(was, `${release}-a`);
      moved(a, here, kinds);
      step(`A: moved from ${release} to this build, asleep`);
      a.walk = await serving(here, a.dir, a, walking(points, 2));
      lost(a);
      const b = back(a, 'back');
      assert.match(b.r.stdout, OWN);
      await same(a, b, `A: made at ${release}, lost after its first start here`);
      rmSync(a.d, { recursive: true });
      if (shipped) continue;

      const ship = again(was, `${release}-s`), now = Date.now();
      writeFileSync(join(ship.root, 'health', `${ship.instance}.log`), `${now - 60_000} start\n${now - 50_000} ready\n${now - 40_000} asleep\n`);
      const r = sh(join(BIN, 'ops'), ['support-ship'], { env: ship.env });
      // Its log may end a few records after the last piece that was shipped, as after any hard stop: that is said, with exit 1.
      assert.equal(r.status, /^log-missing /m.test(r.stdout) ? 1 : 0, `support-ship: ${r.stdout}${r.stderr}`);
      assert.match(r.stdout, /^shipped \S+: support, /m);
      assert.doesNotMatch(r.stdout, /^(missing|unread|replaced) /m);
      lost(ship);
      const s = back(ship, 'shipped');
      assert.match(s.r.stdout, OWN);
      await same(ship, s, `C: never started here, no template, after support-ship; started by ${release}`, old);
      rmSync(ship.d, { recursive: true });

      const c = again(was, `${release}-c`);
      lost(c);
      const no = back(c, 'refused');
      assert.equal(no.r.status, 2, `refused: ${no.r.stdout}${no.r.stderr}`);
      assert.match(no.r.stderr, NO_SUPPORT);
      assert.doesNotMatch(no.r.stdout, /restored to/);
      assert.deepEqual(no.left, [], 'nothing is left');
      step(`C: never started here, no template: refused: ${no.r.stderr.trim().split('\n').at(-1)}`);
      await same(c, back(c, 'kept', was.catalogue, old), `C: with the template of ${release}`, old, c.own, true);
      rmSync(c.d, { recursive: true });
    }

    // B: this build's release, then one with a kind more. Its program is the same one under another hash.
    const fewer = join(d, 'fewer'), next = join(d, 'next');
    cpSync(kinds, fewer, { recursive: true });
    rmSync(join(fewer, 'signage/lit_sign.json'));
    writeFileSync(next, `#!/bin/sh\nexec '${here}' "$@"\n`, { mode: 0o755 });
    const m = await made('here', BIN, ROOT, fewer), first = support(m.dir);
    step('B: made here');
    moved(m, next, kinds);
    const given = support(m.dir), added = Object.keys(given).filter((f) => given[f] !== first[f]);
    assert.ok(added.some((f) => /^entries\/.*lit_sign/.test(f)), `the release gave it the kind: ${added.join(' ')}`);
    const asleep = again(m, 'here-asleep');
    lost(asleep);
    const before = back(asleep, 'back');
    assert.match(before.r.stdout, OWN);
    await same(asleep, before, 'B: lost between a release and its next start', here, first);
    rmSync(asleep.d, { recursive: true });
    m.walk = await serving(next, m.dir, m, walking(points, 2));
    lost(m);
    const after = back(m, 'back');
    assert.match(after.r.stdout, OWN);
    await same(m, after, 'B: lost after its first start on that release');
    step('done');
  } finally {
    rmSync(d, { recursive: true, force: true });
  }
});

// #10234: a release mends an entry of a world made from a template. Its `boot` names the one it was made with, and
// `entries.made` in its folder says which text a release put there and keeps the first. With MADE_BIN, MADE_ROOT the world
// is made and served by that older build, and opened by it again after the rollback. Without, the older build is this one
// behind a script that knows of none of it, as those from before do: it has no question about entries, and what it is
// given to try has no list.
test('a world whose entries a release mended comes back whole, or with the ones it was made with, or not at all', async () => {
  const d = mkdtempSync(join(tmpdir(), 'rme-')), here = join(d, 'worldd-of-the-release'), older = process.env.MADE_BIN ? join(MADE_BIN, 'worldd') : join(d, 'worldd-of-before'), kinds = join(ROOT, 'content/kinds');
  const none = join(d, 'none'), shelf = 'containers/swap_shelf.json';
  mkdirSync(none);
  writeFileSync(here, `#!/bin/sh\nexec '${join(BIN, 'worldd')}' "$@"\n`, { mode: 0o755 });
  if (!process.env.MADE_BIN) {
    const lacks = 'if [ "$1" = entries ]; then echo usage >&2; exit 2; fi\nif [ "$1" = serve ] && [ -n "$WORLDD_REHEARSAL" ]; then rm -rf "$3/entries.made"; fi';
    writeFileSync(older, `#!/bin/sh\n${lacks}\nexec '${join(BIN, 'worldd')}' "$@"\n`, { mode: 0o755 });
  }
  try {
    // The release before has a shelf with less room in its places.
    const before = join(d, 'kinds-before');
    cpSync(join(MADE_ROOT ?? ROOT, 'content/kinds'), before, { recursive: true });
    const narrow = JSON.parse(readFileSync(join(before, shelf), 'utf8'));
    narrow.slots.shelf.fits_mm[0] -= 50;
    writeFileSync(join(before, shelf), JSON.stringify(narrow));
    const m = machine(join(d, 'm')), tmp = join(m.d, 'new');
    const template = published(join(d, 'template'), MADE_BIN, MADE_ROOT ?? ROOT, before);
    const fork = sh(older, ['fork', '--from', join(template, NAME, 'ckpt'), '--template', join(template, NAME), '--to', tmp, '--through', CREATOR, '--scope', SCOPE]);
    assert.equal(fork.status, 0, `fork: ${fork.stderr}`);
    m.instance = JSON.parse(readFileSync(join(tmp, 'world.json'), 'utf8')).name;
    m.dir = join(m.root, 'worlds', m.instance);
    renameSync(tmp, m.dir);
    staged(m, older);
    pinned(m.instance, m.env, older);
    await serving(older, m.dir, m, async () => {});
    const first = support(m.dir), entries = (s) => Object.fromEntries(Object.entries(s).filter(([f]) => f.startsWith('entries/')));
    assert.ok(!Object.keys(first).some((f) => f.startsWith('entries.made')), 'a world no release has changed has no list');
    // A build from before #9580 ships no support of its own.
    const shipped = files(m.backup).some((f) => /\/support$/.test(f));

    // The release: seen before it, then as it moves a sleeper; the world starts on it, and its stores are shipped.
    const plan = sh(here, ['entries', 'plan', '--dir', m.dir, '--kinds', kinds]);
    console.log(`the plan:\n${plan.stdout}`);
    assert.match(plan.stdout, /^entries: \S+: change eden:swap_shelf /m);
    assert.deepEqual(support(m.dir), first, 'a plan changes nothing');
    moved(m, here, kinds);
    await serving(here, m.dir, m, async () => {});
    const own = support(m.dir), at = 'eden.swap_shelf.json';
    assert.notEqual(own[`entries/${at}`], first[`entries/${at}`], 'the release\'s shelf');
    assert.equal(own[`entries.made/${at}`], first[`entries/${at}`], 'and the one it was made with, kept');
    assert.ok(own['entries.made/changes']);
    assert.deepEqual([own.boot, own.header], [first.boot, first.header]);
    // The kinds the release added to the older one's are the world's from now on, on the way back too (#6802).
    const added = Object.fromEntries(Object.entries(entries(own)).filter(([f]) => !(f in first)));
    const made = { ...entries(first), ...added };
    console.log(`added by the release: ${Object.keys(added).join(' ') || 'none'}`);

    // The machine lost: what the bucket holds is the whole world.
    const back = (name, env) => restore(d, name, m.instance, none, m.store, env);
    const whole = back('whole', m.env);
    assert.equal(whole.r.status, 0, `${whole.r.stdout}${whole.r.stderr}`);
    assert.deepEqual(support(whole.to), own, 'its support, byte for byte');
    const up = await starts(whole.to, m.env);
    assert.ok(up.ok, `it starts; it said:\n${up.said}`);

    if (shipped) {
      // A copy of its support by a tool that does not know the list: every one of it is the same but for those files.
      const blind = join(d, 'blind');
      cpSync(m.backup, blind, { recursive: true });
      const lacking = (plain) => {
        const out = [];
        for (let i = 0; i < plain.length;) {
          const n = plain.readUInt32BE(i), name = plain.subarray(i + 4, i + 4 + n).toString();
          const end = i + 12 + n + Number(plain.readBigUInt64BE(i + 4 + n));
          if (!name.startsWith('entries.made/')) out.push(plain.subarray(i, end));
          i = end;
        }
        return Buffer.concat(out);
      };
      let cut = 0;
      for (const f of files(blind).filter((f) => /\/support$|\/supports\//.test(f))) {
        const plain = opened(readFileSync(join(blind, f)), f), less = lacking(plain);
        if (less.length === plain.length) continue;
        cut += 1;
        rmSync(join(blind, f));
        const to = f.endsWith('/support') ? f : f.replace(/[0-9a-f]{64}$/, createHash('sha256').update(less).digest('hex'));
        writeFileSync(join(blind, to), sealed(less, to));
      }
      assert.ok(cut >= 2, `the newest copy and the one kept beside it: ${cut}`);
      const blindEnv = { ...m.env, SOULS_BACKUP_URL: `folder:${blind}` };
      // It is not used, and says why. The copy from before the release fits: the world comes back as it was made.
      const earlier = back('earlier', blindEnv);
      console.log(`a copy without the list: exit ${earlier.r.status}\n${earlier.r.stdout}${earlier.r.stderr}`);
      assert.equal(earlier.r.status, 0);
      assert.match(earlier.r.stdout, /does not fit its facts and header \(.*a file boot names differs\): not used: its newest copy/);
      assert.deepEqual(entries(support(earlier.to)), entries(first), 'the entries it was made with');
      const up2 = await starts(earlier.to, blindEnv);
      assert.ok(up2.ok, `it starts; it said:\n${up2.said}`);
      // With no copy from before: refused, and nothing is left.
      for (const f of files(blind).filter((f) => /\/supports\//.test(f))) {
        if (unpacked(opened(readFileSync(join(blind, f)), f))[`entries/${at}`] === first[`entries/${at}`]) rmSync(join(blind, f));
      }
      const no = back('none', blindEnv);
      console.log(`and none from before: exit ${no.r.status}\n${no.r.stderr}`);
      assert.equal(no.r.status, 2, 'refused, not "restored"');
      assert.match(no.r.stderr, /restore-support-mismatch/);
      assert.deepEqual(no.left, [], 'nothing is left');
    }

    // The release goes back: the entries the world was made with, and the older build opens it. It is not waited for to
    // the limit of what a rollback does about entries (300 s), though it refuses the copy it is asked on.
    const began = Date.now();
    const roll = sh(join(BIN, 'deploy'), ['rollback', m.instance, build(older), '--from', build(here), '--leave-asleep', '--kinds', before], { env: asleep(m) });
    console.log(`the rollback: exit ${roll.status}\n${roll.stdout}${roll.stderr}`);
    assert.equal(roll.status, 0);
    assert.ok(Date.now() - began < 240_000, `the rollback took ${Date.now() - began} ms`);
    // MADE_KEEPS: the older build starts with the entries a release put there. They stay, but for those it may not read.
    let after = made;
    if (process.env.MADE_KEEPS) {
      assert.match(roll.stdout, /the old build starts with the entries a release put there: they stay/);
      assert.doesNotMatch(roll.stdout, /not put back/, 'the taking back did not fail');
      const read = sh(older, ['entries', 'unread', '--dir', m.dir]);
      console.log(`what the older build says of them: ${read.stdout.trim()}`);
      assert.match(read.stdout, /^entries-fit$/m, 'it starts with them');
      assert.match(read.stdout, /^entries-unread 0$/m, 'and reads each of them');
      after = entries(support(m.dir));
      const theirs = entries(own), back = Object.keys(after).filter((f) => after[f] !== theirs[f]);
      console.log(`after the rollback: ${back.length} as before the release, ${Object.keys(after).length - back.length} as the release has them`);
      assert.deepEqual(Object.keys(after).sort(), Object.keys(theirs).sort());
      for (const f of back) assert.equal(after[f], first[f], `${f} is one of the two`);
      assert.equal(after[`entries/${at}`], theirs[`entries/${at}`], 'the shelf stays');
    } else assert.match(roll.stdout, /put back eden:swap_shelf .*\(from what the world was made with\)/);
    assert.deepEqual(entries(support(m.dir)), after);
    await serving(older, m.dir, m, async () => {});
    assert.deepEqual(entries(support(m.dir)), after, 'and it served them');

    // The release again: the same entries, and the world's own list of what a release put there still says so. What the
    // rollback took out is kept beside it, and comes back from the backup as the rest does.
    moved(m, here, kinds);
    await serving(here, m.dir, m, async () => {});
    const again = support(m.dir);
    assert.deepEqual(entries(again), entries(own), 'the release\'s once more');
    assert.equal(again[`entries.made/left/${at}`], own[`entries/${at}`]);
    const last = back('last', m.env);
    assert.equal(last.r.status, 0, `${last.r.stdout}${last.r.stderr}`);
    assert.deepEqual(support(last.to), again, 'its support, byte for byte');
    const up3 = await starts(last.to, m.env);
    assert.ok(up3.ok, `it starts; it said:\n${up3.said}`);
  } finally {
    rmSync(d, { recursive: true, force: true });
  }
});
