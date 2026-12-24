// #9580: `ops support-ship` puts what a restore needs of a world beside its log into the bucket, for worlds that do not
// do it themselves. On copies in folders, with the built programs, a machine that holds:
//   asleep    a fork of `pond-village` as an older release published it, served by a build that shipped no support
//             (its facts and world.json are in the bucket, its support is not), asleep since; no template of that
//             release is left. Later a release changes its entries without starting it.
//   archived  such a fork that never shipped anything, under a local archive fence.
//   running   an imported (seeded) world, served now, with nothing in the bucket.
//   damaged   a fork with one entry cut short: never shipped as good.
//   gone      a world in the list whose folder is gone and of which the bucket holds nothing.
// Only the first has shipped its log, so by hand only it ever `fits`; the rest is judged as a release asks it.
// The first is then lost and restored from the bucket alone, with no template: the same bytes, and it starts.
// The second case is forty worlds: a run killed halfway and run again, two runs at once, and how long `--check` takes.
//
//   cargo build -p worldd -p templates -p ops -p supervisor && node --test tools/ops/support-ship.test.mjs
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { chmodSync, copyFileSync, cpSync, existsSync, mkdirSync, mkdtempSync, openSync, readFileSync, readdirSync, rmSync, statSync, symlinkSync, utimesSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { PARTS } from './archive-data.mjs';

const V2 = resolve(import.meta.dirname, '../..'), ROOT = resolve(V2, '..');
const BIN = join(process.env.CARGO_TARGET_DIR ? resolve(V2, process.env.CARGO_TARGET_DIR) : join(V2, 'target'), 'debug');
const NAME = 'pond-village', CREATOR = `${'ab'.repeat(16)}:1`;
// A world's support: every part of its folder but the header, the words, the log's cut and the checkpoints.
const SUPPORT = PARTS.filter((n) => !['header', 'log.text', 'log.cut', 'checkpoints'].includes(n));

const sh = (program, args, opt = {}) => spawnSync(program, args, { encoding: 'utf8', timeout: 600_000, maxBuffer: 1 << 28, ...opt });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
/** Every file under `root`, the folder store's own locks and the half-written file a killed put leaves (`.new`) left out. */
const files = (root) => (existsSync(root) ? readdirSync(root, { recursive: true }).map(String).filter((f) => !f.startsWith('.') && !f.endsWith('.new') && statSync(join(root, f), { throwIfNoEntry: false })?.isFile()).sort() : []);
const hash = (p) => createHash('sha256').update(readFileSync(p)).digest('hex');
/** Every file under `root` with its hash: what a bucket holds. */
const held = (root) => Object.fromEntries(files(root).map((f) => [f, hash(join(root, f))]));
const ok = (r, what) => assert.equal(r.status, 0, `${what}: ${r.stdout}${r.stderr}`);

/** The world's facts and support, file by file, as hashes. */
const support = (dir) => Object.fromEntries(Object.entries(held(dir)).filter(([f]) => SUPPORT.some((n) => f === n || f.startsWith(`${n}/`))));

function seeded(facts, to, kinds) {
  const [x, z] = JSON.parse(readFileSync(join(ROOT, 'worlds/templates', NAME, 'entry.json'), 'utf8')), m = (v) => (v + Math.sign(v) / 2) / 1000;
  ok(sh(join(BIN, 'worldd'), ['seed', '--facts', facts, '--souls', '0', '--at', `${m(x)},${m(z)}`, '--dir', to, '--entries', kinds]), 'seed');
  return to;
}

/** `pond-village` as a release publishes it with `kinds` as its library: the template's folder. */
function published(d, kinds) {
  const src = join(ROOT, 'worlds/templates', NAME), out = join(d, 'out');
  mkdirSync(d, { recursive: true });
  ok(sh(join(BIN, 'templates'), [join(src, 'facts.json'), out, '--name', NAME, '--support', seeded(join(src, 'facts.json'), join(d, 'support'), kinds)]), 'publish');
  return join(out, NAME);
}

/** A machine in folders: its worlds, its world list, its run folder, its bucket, and the settings the command reads. */
function machine(d) {
  const root = join(d, 'data'), backup = join(d, 'backup'), key = join(d, 'key'), fences = join(d, 'fences');
  for (const p of [join(root, 'worlds'), join(root, 'health'), join(root, 'directory'), join(d, 'run'), fences]) mkdirSync(p, { recursive: true });
  writeFileSync(key, 'a test passphrase, never production\'s\n');
  const env = { PATH: process.env.PATH, HOME: d, TMPDIR: d, WORLDS_ROOT: root, SOULS_ARCHIVE_FENCES: fences, SOULS_BACKUP_URL: `folder:${backup}`, SOULS_BACKUP_KEY_FILE: key };
  const rows = [], list = () => writeFileSync(join(root, 'directory/world-list'), JSON.stringify({ worlds: rows }));
  return {
    /** The world's row with `more` in it. */
    row(w, more) { Object.assign(rows.find((r) => w.startsWith(r.lineage)), more); list(); },
    /** A row of a world that has no folder here. */
    far(row) { rows.push(row); list(); },
    root, backup, env, fences,
    dir: (w) => join(root, 'worlds', w),
    /** The world made in `from` placed as its instance, with its row in the list. */
    place(from, template) {
      const w = JSON.parse(readFileSync(join(from, 'world.json'), 'utf8')).name, [lineage, zone, counter] = w.split('-');
      cpSync(from, join(root, 'worlds', w), { recursive: true });
      rows.push({ name: `w${rows.length}`, lineage, zone: `${zone}:${counter}`, creator: CREATOR, ...(template ? { template } : {}) });
      list();
      return w;
    },
    lived: (w, how) => writeFileSync(join(root, 'health', `${w}.log`), `${Date.now() - 60_000} start\n${Date.now() - 50_000} ready\n${Date.now() - 40_000} ${how}\n`),
    /** What a release says of these worlds before it replaces a template (#9562): release.sh's own functions, with this
     * command, the worlds in `gone` named by the operator. The script is run without its last line, which calls `main`. */
    release(does, gone = []) {
      const etc = join(d, 'etc'), rel = join(d, 'rel'), script = join(d, 'release-functions.sh');
      if (!existsSync(rel)) { for (const p of [etc, join(rel, 'bin')]) mkdirSync(p, { recursive: true }); symlinkSync(join(BIN, 'ops'), join(rel, 'bin/ops')); }
      writeFileSync(join(etc, 'secrets.env'), `SOULS_BACKUP_URL=folder:${backup}\nSOULS_BACKUP_KEY_FILE=${key}\n`);
      writeFileSync(join(etc, 'support-missing'), gone.map((w) => `${w}\n`).join(''));
      const whole = readFileSync(join(V2, 'tools/ops/release/release.sh'), 'utf8'), functions = whole.replace(/^if .*; else main "\$@"; fi$/m, '');
      assert.notEqual(functions, whole, 'the script\'s last line, which runs it, is where this looks for it');
      writeFileSync(script, `${functions}\n${does} "$1" || echo "$WAITS"\n`);
      const r = sh('bash', [script, rel], { env: { ...env, RELEASE_DATA: d, RELEASE_ETC: etc } });
      console.log(`release.sh ${does}: exit ${r.status}\n${r.stdout}${r.stderr}`);
      return r.stdout.trim();
    },
    ship(args = [], more = {}) {
      const r = sh(join(BIN, 'ops'), ['support-ship', ...args], { env: { ...env, ...more } });
      console.log(`ops support-ship ${args.join(' ')}: exit ${r.status}\n${r.stdout}${r.stderr}`);
      return { ...r, of: (w) => r.stdout.split('\n').filter((l) => l.includes(` ${w}: `)).filter((l) => !/^(shipped|replaced) /.test(l)).join('\n') };
    },
  };
}

function forked(template, to, scope) {
  ok(sh(join(BIN, 'worldd'), ['fork', '--from', join(template, 'ckpt'), '--template', template, '--to', to, '--through', CREATOR, '--scope', scope]), 'fork');
  return to;
}

/** `worldd serve` of a world, ready; its `stop` kills it as a lost machine does, its `sleep` ends it as its machine does. */
async function served(dir, socket, args, env, until = /listening/) {
  const child = spawn(join(BIN, 'worldd'), ['serve', '--dir', dir, '--socket', socket, ...args], { env, stdio: ['ignore', 'pipe', 'pipe'] });
  let said = '', gone = null;
  child.stdout.on('data', (b) => (said += b));
  child.stderr.on('data', (b) => (said += b));
  child.on('exit', (code, signal) => (gone = `${code ?? signal}`));
  const end = Date.now() + 120_000;
  while (gone === null && !until.test(said) && Date.now() < end) await sleep(100);
  const endBy = async (signal) => { child.kill(signal); while (gone === null) await sleep(20); };
  const stop = () => endBy('SIGKILL');
  if (gone !== null || !until.test(said)) { await stop(); assert.fail(`the world did not start:\n${said}`); }
  return { stop, sleep: () => endBy('SIGTERM'), said: () => said };
}

const made = (backup, w, name) => files(backup).filter((f) => f.startsWith(`store/worlds/${w.split('-')[0]}/`) && f.endsWith(`/${name}`));

test('every world\'s support, facts and world.json reach the bucket, and a world comes back from them with no template', async () => {
  const d = mkdtempSync(join(tmpdir(), 'ss-'));
  const running = [];
  try {
    const kinds = join(ROOT, 'content/kinds'), older = join(d, 'kinds-older'), src = join(ROOT, 'worlds/templates', NAME);
    cpSync(kinds, older, { recursive: true });
    rmSync(join(older, 'signage/lit_sign.json'));
    const template = published(join(d, 'older'), older);
    const m = machine(d), bucket = () => held(m.backup);

    const asleep = m.place(forked(template, join(d, 'a'), '1a'.repeat(16)), NAME);
    const archived = m.place(forked(template, join(d, 'b'), '2b'.repeat(16)), NAME);
    const damaged = m.place(forked(template, join(d, 'c'), '3c'.repeat(16)), NAME);
    const seed = m.place(seeded(join(src, 'facts.json'), join(d, 's'), kinds));
    const gone = m.place(forked(template, join(d, 'g'), '4d'.repeat(16)), NAME);
    rmSync(template, { recursive: true });
    rmSync(m.dir(gone), { recursive: true });
    writeFileSync(join(m.fences, archived), '{}');
    const cut = join(m.dir(damaged), 'entries', readdirSync(join(m.dir(damaged), 'entries'))[0]);
    writeFileSync(cut, readFileSync(cut).subarray(0, 40));

    // The world that sleeps ran on a build that ships its log, its facts and its world.json, and no support. It was
    // reseeded once, so its log lies under a label, which the build did not ship either.
    const label = join(m.dir(asleep), 'generation');
    writeFileSync(label, 'r1\n');
    const pin = sh(join(BIN, 'supervisor'), ['pin', asleep, `1220${hash(join(BIN, 'worldd'))}`], { env: m.env });
    ok(pin, 'pin');
    const store = join(m.root, 'directory');
    const once = await served(m.dir(asleep), join(d, 'run/a'), ['--store', `folder:${store}`, '--machine', 'm-a'], { ...m.env, SOULS_BACKUP_SHIP_S: '1' });
    for (let i = 0; i < 300 && !['facts', 'world-json', 'support', 'generation'].every((n) => made(m.backup, asleep, n).length); i++) await sleep(100);
    // Until its log is in the store as well: a record waits up to 10 s for its piece, and a stop ships no last one.
    for (let last = '', still = 0; still < 12; await sleep(1_000)) {
      const now = files(store).join('\n');
      still = now === last && /(^|\n)g\/r1\/part\//.test(now) ? still + 1 : 0;
      last = now;
    }
    await once.sleep();
    for (const n of ['support', 'generation']) for (const f of made(m.backup, asleep, n)) rmSync(join(m.backup, f));
    // The support that start kept beside the newest: put back once the world has gone through what a check says of it.
    const [placed] = files(m.backup).filter((f) => f.includes('/supports/')), sealed = readFileSync(join(m.backup, placed));
    rmSync(join(m.backup, placed));
    const heldList = join(m.dir(asleep), 'entries.held');
    writeFileSync(heldList, '{"held":[{"kind":"eden:bench","why":"a reason"}],"pinned":0}\n');
    m.lived(asleep, 'asleep');
    const own = support(m.dir(asleep));

    // The imported world runs, without a bucket: nothing of it is there.
    const bare = { PATH: process.env.PATH, HOME: d, TMPDIR: d };
    const run = await served(m.dir(seed), join(d, 'run', `${seed}.sock`), [], bare);
    running.push(run);
    // Rows that are not this machine's to judge: a world of another machine, and one whose row names no world.
    m.far({ name: 'far', lineage: '5e'.repeat(16), zone: `${'cd'.repeat(16)}:0`, machine: 'm2', creator: CREATOR });
    m.far({ name: 'odd', lineage: 'none', zone: 'none', creator: CREATOR });

    // --check: says what each world lacks, and writes nothing.
    const at0 = bucket();
    const before = m.ship(['--check']);
    assert.equal(before.status, 1);
    assert.match(before.of(asleep), /^missing \S+: not in the bucket: support, generation \(made from pond-village; asleep; its log to record \d+, all the folder has, last written \d+ min ago\)$/);
    assert.match(before.of(archived), /^missing \S+: not in the bucket: support, facts\.json, world\.json \(made from pond-village; archived; its log: not in the store: it holds no record of it\)$/);
    assert.match(before.of(seed), /^missing \S+: not in the bucket: support, facts\.json, world\.json \(seeded; running; its log: not in the store: it holds no record of it\)$/);
    assert.match(before.stdout, /^support-ship: 5 worlds: 0 fit, 5 missing, 0 without their log, 0 unread; on another machine by the world list, not looked at: 1; /m);
    assert.match(before.stderr, /^support-ship: a row of the world list names no world: none-none$/m);
    assert.match(before.of(damaged), /^missing \S+: nothing left to ship: its folder: entries\/\S+: .+; the bucket: no support /);
    assert.match(before.of(gone), /^missing \S+: nothing left to ship: its folder is gone; the bucket: no support /);
    assert.match(m.release('supported'), /^no support in the bucket for 5 worlds \((3 not in the bucket, 2 nothing left to ship|2 nothing left to ship, 3 not in the bucket)\), named in /, 'a release reads each line\'s reason');
    const [, copies, , bytes] = before.stdout.match(/^support-ship: (\d+) copies \((\d+) files, (\d+) bytes\) would go to the bucket$/m) ?? [];
    assert.equal(copies, '8', 'two of the asleep world\'s, three each of the archived and the running one');
    assert.ok(Number(bytes) > 1_000_000, `the sum is said: ${bytes}`);
    assert.deepEqual(bucket(), at0, 'nothing was written');

    // Over the limit, or while a release is seen: refused, nothing written.
    const over = m.ship(['--most-mb', '1']);
    assert.equal(over.status, 3);
    assert.match(over.stdout, /that is over 1 MB: stopped, nothing written/);
    mkdirSync(join(m.dir(archived), 'entries.next'));
    const staged = m.ship();
    assert.equal(staged.status, 3);
    assert.match(staged.stderr, /a release is running \(\S+ has entries\.next\): run this again/);
    rmSync(join(m.dir(archived), 'entries.next'), { recursive: true });
    if (process.platform === 'linux') {
      // As `release.sh remote` runs itself on a machine: the script on bash's input, its words after `-s --`.
      writeFileSync(join(d, 'release.sh'), 'sleep 60\ntrue\n');
      for (const args of [[join(d, 'release.sh'), 'move', 'abc'], ['-s', '--', 'placement', 'abc', 'apply']]) {
        const release = spawn('bash', args, { stdio: [openSync(join(d, 'release.sh'), 'r'), 'ignore', 'ignore'] });
        await sleep(300);
        const during = m.ship();
        release.kill('SIGKILL');
        assert.equal(during.status, 3);
        assert.match(during.stderr, /a release is running \(release\.sh (move|placement)\)/);
      }
    }
    // A folder whose restore was cut off is not whole, whatever is in it.
    const mark = join(m.dir(archived), 'restore-unfinished');
    writeFileSync(mark, '');
    assert.match(m.ship(['--world', archived]).of(archived), /^missing \S+: nothing left to ship: its folder: a restore into it was cut off; the bucket: no support /);
    rmSync(mark);
    assert.equal(m.ship([], { SOULS_BACKUP_URL: '' }).status, 3, 'no bucket named');
    assert.equal(m.ship(['--chek']).status, 2, 'wrong use');
    assert.deepEqual(bucket(), at0, 'nothing was written');

    // Shipped: what each world has to ship is there, and what lay there is as it was; the damaged one is not there. Only
    // the world whose log is in the store as well comes back without this machine, and only it fits.
    const first = m.ship();
    assert.equal(first.status, 1, 'two worlds have nothing left to ship, and two shipped no log');
    assert.match(first.of(asleep), /^fits /);
    for (const w of [archived, seed]) assert.match(first.of(w), /^log-missing \S+: not in the store: it holds no record of it \(/);
    for (const w of [damaged, gone]) {
      assert.match(first.of(w), /^missing \S+: nothing left to ship/);
      for (const n of ['support', 'facts', 'world-json']) assert.deepEqual(made(m.backup, w, n), [], 'nothing of it is in the bucket');
    }
    assert.equal(m.release('support_ship', [damaged, gone]), 'support: shipped for every world that had none in the bucket, but those named in support-missing');
    assert.match(m.release('supported', [damaged, gone]), /^warn: release\.support-missing: going on without 2 worlds \(2 nothing left to ship\), each named in support-missing$/);
    const at1 = bucket();
    for (const [f, h] of Object.entries(at0)) assert.equal(at1[f], h, `${f} was there and is untouched`);
    assert.equal(Object.keys(at1).length, Object.keys(at0).length + 8);
    // Again: nothing goes, nothing changes. One world alone: 0.
    assert.match(m.ship().stdout, /^support-ship: 0 copies \(0 files, 0 bytes\) go to the bucket$/m);
    assert.equal(m.ship(['--check', '--world', asleep]).status, 0);
    assert.equal(m.ship(['--check', '--world', asleep, '--world', seed]).status, 1);
    const asked = m.ship(['--in-release', '--check', '--world', asleep, '--world', seed]);
    assert.equal(asked.status, 0, 'a release asks for no log');
    for (const w of [asleep, seed]) assert.match(asked.of(w), /^support-fits /);
    writeFileSync(mark, '');
    assert.match(m.ship(['--in-release', '--world', archived]).of(archived), /^support-fits .*its folder: a restore into it was cut off; the bucket's copy is whole\)$/);
    rmSync(mark);
    assert.deepEqual(bucket(), at1);

    // The log: cut short, gone, or behind the folder's.
    const alone = () => m.ship(['--check', '--world', asleep]), logs = files(store).filter((f) => f.startsWith('g/r1/part/'));
    const pieces = logs.map((f) => [join(store, f), readFileSync(join(store, f))]);
    assert.ok(pieces.length > 0);
    const [last, whole] = pieces.at(-1);
    writeFileSync(last, whole.subarray(0, whole.length - 1));
    assert.match(alone().of(asleep), /^log-missing \S+: there but does not read: piece-bad: /);
    for (const [f] of pieces) rmSync(f);
    const without = alone();
    assert.equal(without.status, 1);
    assert.match(without.of(asleep), /^log-missing \S+: not in the store: no piece of it \(/);
    for (const [f, b] of pieces) writeFileSync(f, b);
    const twin = join(d, 'twin'), LOG = ['log', 'log.cut'].filter((f) => existsSync(join(m.dir(asleep), f)));
    cpSync(m.dir(asleep), twin, { recursive: true });
    const on = await served(twin, join(d, 'run/twin'), [], bare);
    await sleep(3_000);
    await on.sleep();
    for (const f of LOG) cpSync(join(m.dir(asleep), f), join(d, `own-${f}`));
    for (const f of LOG) cpSync(join(twin, f), join(m.dir(asleep), f));
    assert.match(alone().of(asleep), /^log-missing \S+: there but ends early: at record \d+ of the folder's \d+ \(/);
    for (const f of LOG) cpSync(join(d, `own-${f}`), join(m.dir(asleep), f));
    assert.equal(alone().status, 0);
    assert.deepEqual(bucket(), at1);

    // The bucket's label is another than the folder's, or the folder has none: a restore would read another log, or none.
    writeFileSync(label, 'r2\n');
    assert.match(alone().of(asleep), /^missing \S+: there but does not fit: generation \(.*its log: not in the store: it holds no record of it\)$/);
    const halfway = join(m.dir(asleep), 'restore-unfinished');
    writeFileSync(halfway, '');
    assert.match(m.ship(['--in-release', '--world', asleep]).of(asleep), /^missing \S+: nothing left to ship: its folder: a restore into it was cut off; the bucket: its generation names another place for the log \(/);
    rmSync(halfway);
    rmSync(label);
    assert.match(m.ship(['--in-release', '--world', asleep]).of(asleep), /^missing \S+: there but does not fit: generation; not replaced, for the bucket's generation names a place for the log and the folder has not \(/);
    writeFileSync(label, 'r1\n');
    assert.equal(alone().status, 0);
    assert.deepEqual(bucket(), at1);

    // A copy that does not open: by hand it is said and left; a release keeps it aside and ships the folder's.
    const [facts] = made(m.backup, archived, 'facts'), good = readFileSync(join(m.backup, facts)), bad = good.subarray(0, good.length - 1);
    writeFileSync(join(m.backup, facts), bad);
    const shut = m.ship();
    assert.match(shut.of(archived), /^missing \S+: there but does not fit: facts\.json; does not open: facts\.json \(/);
    assert.match(shut.of(asleep), /^fits /);
    assert.deepEqual(readFileSync(join(m.backup, facts)), bad, 'by hand it is not replaced');
    const mended = m.ship(['--in-release']);
    assert.match(mended.of(archived), /^support-fits /);
    const badAt = `aside/support-ship/${createHash('sha256').update(bad).digest('hex')}/${facts}`;
    assert.ok(mended.stdout.split('\n').some((l) => l.startsWith(`replaced ${archived}: facts, `) && l.endsWith(`; the copy that lay there, which does not open, is kept at ${badAt}`)));
    assert.deepEqual(readFileSync(join(m.backup, badAt)), bad);
    // Another passphrase opens nothing: no world is judged by it, and nothing is sealed with it.
    const other = join(d, 'other-key');
    writeFileSync(other, 'another test passphrase\n');
    const at1b = bucket(), locked = m.ship(['--in-release'], { SOULS_BACKUP_KEY_FILE: other });
    assert.equal(locked.status, 3);
    assert.match(locked.stderr, /could not ask: backup-key: it opens none of the \d+ copies looked at/);
    assert.deepEqual(bucket(), at1b);
    rmSync(join(m.backup, 'aside'), { recursive: true });
    writeFileSync(join(m.backup, facts), good);

    // A folder that lost a file `boot` does not name is whole by all that can be asked, and poorer than the bucket's copy.
    const names = join(m.dir(archived), 'world.kinds'), kept = readFileSync(names);
    rmSync(names);
    assert.match(m.ship(['--in-release']).of(archived), /^missing \S+: there but does not fit: support; not replaced, for the bucket's support has world\.kinds and the folder has not \(/);
    writeFileSync(names, kept);
    assert.deepEqual(bucket(), at1);

    // A release changes the entries of the world that sleeps, and does not start it: the bucket's copy is older.
    const added = JSON.parse(readFileSync(join(kinds, 'signage/lit_sign.json'), 'utf8'));
    const name = `${added.kind.replaceAll(':', '.')}.json`;
    assert.ok(!existsSync(join(m.dir(asleep), 'entries', name)), 'the older library had no such kind');
    writeFileSync(join(m.dir(asleep), 'entries', name), JSON.stringify(added));
    // The list of the kinds it held goes with the release that held them: that is no file the folder has lost.
    rmSync(heldList);
    const old = m.ship();
    assert.equal(old.status, 1);
    assert.match(old.of(asleep), /^missing \S+: there but does not fit: support \(/, 'by hand it is not replaced');
    assert.match(m.release('supported', [damaged, gone]), /^no support in the bucket for 1 world \(1 there but does not fit\), named in /);
    assert.deepEqual(bucket(), at1);
    const [copy] = made(m.backup, asleep, 'support');
    const inRelease = m.ship(['--in-release']);
    assert.match(inRelease.of(asleep), /^support-fits /);
    const at2 = bucket(), aside = files(m.backup).filter((f) => f.startsWith('aside/'));
    assert.equal(aside.length, 1);
    assert.ok(inRelease.stdout.split('\n').some((l) => l.startsWith(`replaced ${asleep}: support, `) && l.endsWith(`; the copy that lay there is kept at ${aside[0]}`)));
    assert.match(aside[0], new RegExp(`^aside/support-ship/[0-9a-f]{64}/${copy}$`));
    assert.equal(at2[aside[0]], at1[copy], 'the older copy is kept, as it was');
    assert.notEqual(at2[copy], at1[copy]);
    for (const [f, h] of Object.entries(at1)) if (f !== copy) assert.equal(at2[f], h, `${f} is untouched`);
    const changed = support(m.dir(asleep));
    assert.equal(m.ship(['--in-release', '--check', '--world', asleep]).status, 0);

    // A folder a world left behind when it moved to another machine is not put over what the world ships from there.
    writeFileSync(join(m.dir(archived), 'entries', name), JSON.stringify(added));
    m.row(archived, { machine: 'm2' });
    assert.match(m.ship(['--in-release', '--world', archived]).of(archived), /^missing \S+: there but does not fit: support \(/);
    assert.deepEqual(bucket(), at2, 'nothing was written');
    m.row(archived, { machine: undefined });
    rmSync(join(m.dir(archived), 'entries', name));
    // Nor is one whose world has been claimed from another folder since, whatever its row says.
    const moved = join(d, 'moved'), extra = join(m.dir(asleep), 'entries/another.json');
    cpSync(m.dir(asleep), moved, { recursive: true });
    await (await served(moved, join(d, 'run/m'), ['--store', `folder:${store}`, '--machine', 'm-b'], { PATH: process.env.PATH, HOME: d, TMPDIR: d }, /shipping: epoch 2 /)).stop();
    writeFileSync(extra, JSON.stringify({ ...added, kind: 'eden:another' }));
    assert.match(m.ship(['--in-release', '--world', asleep]).of(asleep), /^support-fits .*its folder: another holds this world's claim \(epoch 2, machine m-b\).*; the bucket's copy is whole\)$/);
    assert.deepEqual(bucket(), at2, 'nothing was written');
    rmSync(extra);

    // A running world: a change of the last minutes is its own to ship; an older one is a gap, and never replaced here.
    const entry = join(m.dir(seed), 'entries', readdirSync(join(m.dir(seed), 'entries'))[0]), was = readFileSync(entry);
    writeFileSync(entry, `${was}\n`);
    assert.match(m.ship(['--in-release', '--check']).of(seed), /^support-fits .*a change of the last minutes is the world's own to ship; 1 of \d+ entries changed since it was seeded/);
    const long = new Date(Date.now() - 3_600_000);
    utimesSync(entry, long, long);
    assert.match(m.ship(['--in-release']).of(seed), /^missing \S+: there but does not fit: support \(seeded; running/);
    writeFileSync(entry, was);
    // Gone from its own folder, whose date a running world renews all the time: that is a gap at once.
    const lost = join(m.dir(seed), 'header.kinds'), had = readFileSync(lost);
    rmSync(lost);
    assert.match(m.ship(['--in-release', '--check']).of(seed), /^missing \S+: there but does not fit: support; not replaced, .* has header\.kinds /);
    writeFileSync(lost, had);
    assert.deepEqual(bucket(), at2, 'nothing was written');

    // The machine is lost. The world that slept comes back from the bucket alone; there is no template of its release.
    for (const r of running.splice(0)) await r.stop();
    rmSync(m.dir(asleep), { recursive: true });
    writeFileSync(join(m.backup, placed), sealed);
    const checked = m.ship(['--check']), all = `supports kept: 1, ${sealed.length} bytes`;
    assert.match(checked.of(asleep), new RegExp(`^fits \\S+: \\(made from pond-village; asleep; its folder is gone; the bucket's copy is whole; its log to record \\d+; the folder has none to compare; its supports kept: 1, ${sealed.length} bytes\\)$`));
    assert.ok(checked.stdout.includes(`: 1; ${all}; `), 'and how many there are in all, and how large');
    // Only counted: a bucket that does not let them be read makes no world `unread`, and a release does not ask. Here the
    // read of one's size fails; a list that fails is caught in the same place.
    chmodSync(dirname(join(m.backup, placed)), 0o400);
    assert.throws(() => statSync(join(m.backup, placed)), /EACCES/, 'planted (not as root)');
    const release = m.ship(['--in-release', '--check', '--world', asleep]), blind = m.ship(['--check', '--world', asleep]);
    chmodSync(dirname(join(m.backup, placed)), 0o755);
    console.log(`its supports cannot be read: ${release.stdout}${blind.stdout}`);
    assert.equal(release.status, 0);
    assert.match(release.of(asleep), /^support-fits \S+: \(made from pond-village; asleep; its folder is gone; the bucket's copy is whole\)$/);
    assert.match(release.stdout, / 0 unread;.* supports kept: not counted; \d+ bytes read in /);
    assert.equal(blind.status, 0);
    assert.match(blind.of(asleep), /^fits \S+: .*; its supports kept: not counted \(store-error\)\)$/);
    assert.match(blind.stdout, / 0 unread;.* supports kept: 0, 0 bytes, and those of 1 worlds not counted; /);
    const back = (into) => sh(join(BIN, 'ops'), ['world-restore', asleep, '--to', into, '--store', `folder:${store}`], { env: m.env });
    const to = join(d, 'back'), r = back(to);
    console.log(`ops world-restore, no --from: exit ${r.status}\n${r.stdout}${r.stderr}`);
    ok(r, 'the restore');
    assert.match(r.stdout, /^generation: r1, as the world's stores last shipped it$/m);
    assert.match(r.stdout, /^support: the world's own, from its stores/m);
    assert.deepEqual(support(to), changed, 'its facts and support, byte for byte as the folder was');
    assert.deepEqual(Object.keys(changed).filter((f) => own[f] !== changed[f]), [`entries/${name}`]);
    assert.ok(own['entries.held'] && !changed['entries.held'], 'the list of held kinds went with the release');
    const up = await served(to, join(d, 'run/back'), [], bare);
    await up.stop();
    // The copy put aside, copied back over the key it is sealed for, is the older support again.
    copyFileSync(join(m.backup, aside[0]), join(m.backup, copy));
    ok(back(join(d, 'back-older')), 'the restore from the copy put aside');
    assert.deepEqual(support(join(d, 'back-older')), own);
  } finally {
    for (const r of running) await r.stop();
    rmSync(d, { recursive: true, force: true });
  }
});

test('forty worlds: a run killed halfway is run again, two at once do no harm, and a check says how long it takes', async () => {
  const d = mkdtempSync(join(tmpdir(), 'sf-'));
  try {
    const m = machine(d), template = published(join(d, 't'), join(ROOT, 'content/kinds')), all = [];
    const one = forked(template, join(d, 'one'), 'e0'.repeat(16)), text = readFileSync(join(one, 'world.json'), 'utf8'), name = JSON.parse(text).name;
    for (let i = 0; i < 40; i++) {
      // The same world under another name: what a check reads of it is the same as of any other.
      const w = `${(0xa0 + i).toString(16).repeat(16)}${name.slice(32)}`;
      writeFileSync(join(one, 'world.json'), text.replaceAll(name, w));
      all.push(m.place(one, NAME));
      m.lived(all.at(-1), 'asleep');
    }
    assert.equal(new Set(all).size, 40);
    const child = spawn(join(BIN, 'ops'), ['support-ship'], { env: m.env, stdio: ['ignore', 'pipe', 'inherit'] });
    let said = '', gone = false;
    child.on('exit', () => (gone = true));
    child.stdout.on('data', (b) => { said += b; if (said.split('\nshipped ').length > 20) child.kill('SIGKILL'); });
    while (!gone) await sleep(20);
    const half = held(m.backup), n = Object.keys(half).length;
    console.log(`killed with ${n} of 120 copies in the bucket`);
    assert.ok(n >= 19 && n < 120, `${n} copies when it was killed`);

    // Two at once.
    const two = await Promise.all([0, 1].map(() => new Promise((done) => {
      const c = spawn(join(BIN, 'ops'), ['support-ship', '--in-release'], { env: m.env, stdio: ['ignore', 'pipe', 'inherit'] });
      let out = '';
      c.stdout.on('data', (b) => (out += b));
      c.on('close', (code) => done({ code, out }));
    })));
    for (const t of two) assert.equal(t.code, 0, t.out);
    const full = held(m.backup);
    assert.equal(Object.keys(full).filter((f) => /\/(support|facts|world-json)$/.test(f)).length, 120);
    for (const [f, h] of Object.entries(half)) assert.equal(full[f], h, `${f} was there and is untouched`);

    const check = m.ship(['--in-release', '--check']);
    assert.equal(check.status, 0);
    assert.match(check.stdout, /^support-ship: 40 worlds: 40 fit, 0 missing, their logs not looked at, 0 unread; supports kept: not counted; \d+ bytes read in \d+ ms$/m);
    // None of them ever ran, so none has a log in the store: by hand that is no backup.
    const byHand = m.ship(['--check']);
    assert.equal(byHand.status, 1);
    assert.match(byHand.stdout, /^support-ship: 40 worlds: 0 fit, 0 missing, 40 without their log, 0 unread; /m);
  } finally {
    rmSync(d, { recursive: true, force: true });
  }
});
