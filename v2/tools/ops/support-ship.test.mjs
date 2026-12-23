// #9580: `ops support-ship` puts what a restore needs of a world beside its log into the bucket, for worlds that do not
// do it themselves. On copies in folders, with the built programs, a machine that holds:
//   asleep    a fork of `pond-village` as an older release published it, served by a build that shipped no support
//             (its facts and world.json are in the bucket, its support is not), asleep since; no template of that
//             release is left. Later a release changes its entries without starting it.
//   archived  such a fork that never shipped anything, under a local archive fence.
//   running   an imported (seeded) world, served now, with nothing in the bucket.
//   damaged   a fork with one entry cut short: never shipped as good.
//   gone      a world in the list whose folder is gone and of which the bucket holds nothing.
// The first is then lost and restored from the bucket alone, with no template: the same bytes, and it starts.
// The second case is forty worlds: a run killed halfway and run again, two runs at once, and how long `--check` takes.
//
//   cargo build -p worldd -p templates -p ops -p supervisor && node --test tools/ops/support-ship.test.mjs
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawn, spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { cpSync, existsSync, mkdirSync, mkdtempSync, openSync, readFileSync, readdirSync, rmSync, statSync, symlinkSync, utimesSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';

const V2 = resolve(import.meta.dirname, '../..'), ROOT = resolve(V2, '..');
const BIN = join(process.env.CARGO_TARGET_DIR ? resolve(V2, process.env.CARGO_TARGET_DIR) : join(V2, 'target'), 'debug');
const NAME = 'pond-village', CREATOR = `${'ab'.repeat(16)}:1`;
const SUPPORT = ['world.json', 'facts.json', 'facts.courses', 'header.kinds', 'world.kinds', 'boot', 'bodies.json', 'births.json', 'entry.json', 'moves.json', 'stock.json', 'library', 'entries', 'hatches'];

const sh = (program, args, opt = {}) => spawnSync(program, args, { encoding: 'utf8', timeout: 600_000, maxBuffer: 1 << 28, ...opt });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
/** Every file under `root`, the folder store's own locks left out. */
const files = (root) => (existsSync(root) ? readdirSync(root, { recursive: true }).map(String).filter((f) => !f.startsWith('.') && statSync(join(root, f), { throwIfNoEntry: false })?.isFile()).sort() : []);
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
     * command, the worlds in `gone` named by the operator. The script is run without its last line, `main "$@"`. */
    release(does, gone = []) {
      const etc = join(d, 'etc'), rel = join(d, 'rel'), script = join(d, 'release-functions.sh');
      if (!existsSync(rel)) { for (const p of [etc, join(rel, 'bin')]) mkdirSync(p, { recursive: true }); symlinkSync(join(BIN, 'ops'), join(rel, 'bin/ops')); }
      writeFileSync(join(etc, 'secrets.env'), `SOULS_BACKUP_URL=folder:${backup}\nSOULS_BACKUP_KEY_FILE=${key}\n`);
      writeFileSync(join(etc, 'support-missing'), gone.map((w) => `${w}\n`).join(''));
      writeFileSync(script, `${readFileSync(join(V2, 'tools/ops/release/release.sh'), 'utf8').replace(/^main "\$@"$/m, '')}\n${does} "$1" || echo "$WAITS"\n`);
      const r = sh('bash', [script, rel], { env: { ...env, RELEASE_DATA: d, RELEASE_ETC: etc } });
      console.log(`release.sh ${does}: exit ${r.status}\n${r.stdout}${r.stderr}`);
      return r.stdout.trim();
    },
    ship(args = [], more = {}) {
      const r = sh(join(BIN, 'ops'), ['support-ship', ...args], { env: { ...env, ...more } });
      console.log(`ops support-ship ${args.join(' ')}: exit ${r.status}\n${r.stdout}${r.stderr}`);
      return { ...r, of: (w) => r.stdout.split('\n').filter((l) => l.includes(` ${w}: `)).filter((l) => !l.startsWith('shipped ')).join('\n') };
    },
  };
}

function forked(template, to, scope) {
  ok(sh(join(BIN, 'worldd'), ['fork', '--from', join(template, 'ckpt'), '--template', template, '--to', to, '--through', CREATOR, '--scope', scope]), 'fork');
  return to;
}

/** `worldd serve` of a world, ready; its `stop` kills it as a lost machine does. */
async function served(dir, socket, args, env) {
  const child = spawn(join(BIN, 'worldd'), ['serve', '--dir', dir, '--socket', socket, ...args], { env, stdio: ['ignore', 'pipe', 'pipe'] });
  let said = '', gone = null;
  child.stdout.on('data', (b) => (said += b));
  child.stderr.on('data', (b) => (said += b));
  child.on('exit', (code, signal) => (gone = `${code ?? signal}`));
  const end = Date.now() + 120_000;
  while (gone === null && !/listening/.test(said) && Date.now() < end) await sleep(100);
  const stop = async () => { child.kill('SIGKILL'); while (gone === null) await sleep(20); };
  if (gone !== null || !/listening/.test(said)) { await stop(); assert.fail(`the world did not start:\n${said}`); }
  return { stop, said: () => said };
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

    // The world that sleeps ran on a build that ships its log, its facts and its world.json, and no support.
    const pin = sh(join(BIN, 'supervisor'), ['pin', asleep, `1220${hash(join(BIN, 'worldd'))}`], { env: m.env });
    ok(pin, 'pin');
    const store = join(m.root, 'directory');
    const once = await served(m.dir(asleep), join(d, 'run/a'), ['--store', `folder:${store}`, '--machine', 'm-a'], { ...m.env, SOULS_BACKUP_SHIP_S: '1' });
    for (let i = 0; i < 300 && !['facts', 'world-json', 'support'].every((n) => made(m.backup, asleep, n).length); i++) await sleep(100);
    // Until what it ships of its log has stopped changing.
    for (let last = '', still = 0; still < 5; await sleep(1_000)) {
      const now = files(store).join('\n');
      still = now === last ? still + 1 : 0;
      last = now;
    }
    await once.stop();
    for (const f of made(m.backup, asleep, 'support')) rmSync(join(m.backup, f));
    m.lived(asleep, 'asleep');
    const own = support(m.dir(asleep));

    // The imported world runs, without a bucket: nothing of it is there.
    const run = await served(m.dir(seed), join(d, 'run', `${seed}.sock`), [], { PATH: process.env.PATH, HOME: d, TMPDIR: d });
    running.push(run);

    // --check: says what each world lacks, and writes nothing.
    const at0 = bucket();
    const before = m.ship(['--check']);
    assert.equal(before.status, 1);
    assert.match(before.of(asleep), /^missing \S+: not in the bucket: support \(made from pond-village; asleep\)$/);
    assert.match(before.of(archived), /^missing \S+: not in the bucket: support, facts\.json, world\.json \(made from pond-village; archived\)$/);
    assert.match(before.of(seed), /^missing \S+: not in the bucket: support, facts\.json, world\.json \(seeded; running\)$/);
    assert.match(before.of(damaged), /^missing \S+: nothing left to ship: its folder: entries\/\S+: .+; the bucket: no support /);
    assert.match(before.of(gone), /^missing \S+: nothing left to ship: its folder is gone; the bucket: no support /);
    assert.match(m.release('supported'), /^no support in the bucket for 5 worlds \((3 not in the bucket, 2 nothing left to ship|2 nothing left to ship, 3 not in the bucket)\), named in /, 'a release reads each line\'s reason');
    const [, copies, , bytes] = before.stdout.match(/^support-ship: (\d+) copies \((\d+) files, (\d+) bytes\) would go to the bucket$/m) ?? [];
    assert.equal(copies, '7', 'one of the asleep world\'s, three each of the archived and the running one');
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

    // Shipped: each world that has something to ship fits; what lay there is as it was; the damaged one is not there.
    const first = m.ship();
    assert.equal(first.status, 1, 'two worlds have nothing left to ship');
    for (const w of [asleep, archived, seed]) assert.match(first.of(w), /^fits /);
    for (const w of [damaged, gone]) {
      assert.match(first.of(w), /^missing \S+: nothing left to ship/);
      for (const n of ['support', 'facts', 'world-json']) assert.deepEqual(made(m.backup, w, n), [], 'nothing of it is in the bucket');
    }
    assert.equal(m.release('support_ship', [damaged, gone]), 'support: shipped for every world that had none in the bucket, but those named in support-missing');
    assert.match(m.release('supported', [damaged, gone]), /^warn: release\.support-missing: going on without 2 worlds \(2 nothing left to ship\), each named in support-missing$/);
    const at1 = bucket();
    for (const [f, h] of Object.entries(at0)) assert.equal(at1[f], h, `${f} was there and is untouched`);
    assert.equal(Object.keys(at1).length, Object.keys(at0).length + 7);
    // Again: nothing goes, nothing changes. One world alone: 0.
    assert.match(m.ship().stdout, /^support-ship: 0 copies \(0 files, 0 bytes\) go to the bucket$/m);
    assert.equal(m.ship(['--check', '--world', asleep, '--world', seed]).status, 0);
    writeFileSync(mark, '');
    assert.match(m.ship(['--in-release', '--world', archived]).of(archived), /^fits .*its folder: a restore into it was cut off; the bucket's copy is whole\)$/);
    rmSync(mark);
    assert.deepEqual(bucket(), at1);

    // A copy that cannot be read is no answer about that world: 3, whatever the others say.
    const [facts] = made(m.backup, archived, 'facts'), good = readFileSync(join(m.backup, facts));
    writeFileSync(join(m.backup, facts), good.subarray(0, good.length - 1));
    const bad = m.ship(['--check']);
    assert.equal(bad.status, 3);
    assert.match(bad.of(archived), /^unread \S+: backup-sealed: /);
    assert.match(bad.of(asleep), /^fits /);
    writeFileSync(join(m.backup, facts), good);

    // A release changes the entries of the world that sleeps, and does not start it: the bucket's copy is older.
    const added = JSON.parse(readFileSync(join(kinds, 'signage/lit_sign.json'), 'utf8'));
    const name = `${added.kind.replaceAll(':', '.')}.json`;
    assert.ok(!existsSync(join(m.dir(asleep), 'entries', name)), 'the older library had no such kind');
    writeFileSync(join(m.dir(asleep), 'entries', name), JSON.stringify(added));
    const old = m.ship();
    assert.equal(old.status, 1);
    assert.match(old.of(asleep), /^missing \S+: there but does not fit: support \(/, 'by hand it is not replaced');
    assert.match(m.release('supported', [damaged, gone]), /^no support in the bucket for 1 world \(1 there but does not fit\), named in /);
    assert.deepEqual(bucket(), at1);
    const [copy] = made(m.backup, asleep, 'support');
    const inRelease = m.ship(['--in-release']);
    assert.match(inRelease.of(asleep), /^fits /);
    const at2 = bucket(), aside = files(m.backup).filter((f) => f.startsWith('aside/'));
    assert.equal(aside.length, 1);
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

    // A running world: a change of the last minutes is its own to ship; an older one is a gap, and never replaced here.
    const entry = join(m.dir(seed), 'entries', readdirSync(join(m.dir(seed), 'entries'))[0]), was = readFileSync(entry);
    writeFileSync(entry, `${was}\n`);
    assert.match(m.ship(['--check']).of(seed), /^fits .*a change of the last minutes is the world's own to ship; 1 of \d+ entries changed since it was seeded/);
    const long = new Date(Date.now() - 3_600_000);
    utimesSync(entry, long, long);
    assert.match(m.ship(['--in-release']).of(seed), /^missing \S+: there but does not fit: support \(seeded; running/);
    writeFileSync(entry, was);
    assert.deepEqual(bucket(), at2, 'nothing was written');

    // The machine is lost. The world that slept comes back from the bucket alone; there is no template of its release.
    for (const r of running.splice(0)) await r.stop();
    rmSync(m.dir(asleep), { recursive: true });
    assert.match(m.ship(['--check']).of(asleep), /^fits \S+: \(made from pond-village; asleep; its folder is gone; the bucket's copy is whole\)$/);
    const to = join(d, 'back'), r = sh(join(BIN, 'ops'), ['world-restore', asleep, '--to', to, '--store', `folder:${store}`], { env: m.env });
    console.log(`ops world-restore, no --from: exit ${r.status}\n${r.stdout}${r.stderr}`);
    ok(r, 'the restore');
    assert.match(r.stdout, /^support: the world's own, from its stores/m);
    assert.deepEqual(support(to), changed, 'its facts and support, byte for byte as the folder was');
    assert.deepEqual(Object.keys(changed).filter((f) => own[f] !== changed[f]), [`entries/${name}`]);
    const up = await served(to, join(d, 'run/back'), [], { PATH: process.env.PATH, HOME: d, TMPDIR: d });
    await up.stop();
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
      const c = spawn(join(BIN, 'ops'), ['support-ship'], { env: m.env, stdio: ['ignore', 'pipe', 'inherit'] });
      let out = '';
      c.stdout.on('data', (b) => (out += b));
      c.on('close', (code) => done({ code, out }));
    })));
    for (const t of two) assert.equal(t.code, 0, t.out);
    const full = held(m.backup);
    assert.equal(Object.keys(full).filter((f) => /\/(support|facts|world-json)$/.test(f)).length, 120);
    for (const [f, h] of Object.entries(half)) assert.equal(full[f], h, `${f} was there and is untouched`);

    const check = m.ship(['--check']);
    assert.equal(check.status, 0);
    assert.match(check.stdout, /^support-ship: 40 worlds: 40 fit, 0 missing, 0 unread; \d+ bytes read from the bucket in \d+ ms$/m);
  } finally {
    rmSync(d, { recursive: true, force: true });
  }
});
