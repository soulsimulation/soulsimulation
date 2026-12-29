// ship-dual-stage.sh: the historical dual-stage release command (the root-only command is deploy/ship.sh, ship-root.test.mjs). Every eden2/build/browser command is a stub (SHIP_TEST=1 + SHIP_SSH,
// SHIP_SCP, SHIP_NODE, SHIP_PYTHON, SHIP_RELEASE_SH) that logs its argv, so these tests check the step order, that a
// failure stops the run with the live state + rollback + the --from to resume, and --from itself. Nothing leaves the
// machine. Plus unit tests for the step verdicts (ship/checks.mjs) and the walk's wheel-zoom rule (ship/walk.mjs).
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { spawnSync } from 'node:child_process';
import { chmodSync, existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { checkPairCard, checkPoster, checkQuickCheck, checkStall, checkWalks } from './deploy/ship/checks.mjs';
import { NOTCH_FACTOR, badAnswer, keepNodes, namesOf, sortErrors, uploadOf, zoomStep } from './deploy/ship/walk.mjs';

const HERE = dirname(fileURLToPath(import.meta.url));
const SHIP = join(HERE, 'deploy/ship-dual-stage.sh');
const BUILD = 'we-0123456789ab';

// One stub per command: logs "<name>\t<argv>" to $STUB_LOG; exits 1 when "<name> <argv>" contains $STUB_FAIL.
// ssh answers the stage-link read and the backups' last line; node plays the release probe (ready, then waits for
// released or stop, exits $STUB_PROBE_RC).
const STUB = (name) => `#!/usr/bin/env bash
printf '%s\\t%s\\n' ${name} "$*" >> "$STUB_LOG"
if [ -n "\${STUB_FAIL:-}" ] && [[ "${name} $*" == *"$STUB_FAIL"* ]]; then echo "stub ${name}: failing on purpose"; exit 1; fi
case ${name} in
  ssh)
    case "$*" in
      *readlink*) printf '%s\\n' /srv/sim-worlds/releases/we-prevprod0000 /srv/sim-worlds/releases/we-older000000 /srv/sim-old/releases/we-prevprod0000-root /srv/sim-old/releases/we-older000000-root;;
      *compact-backup.sh*) [[ "$*" =~ compact-backup\\.sh\\ (pre-r[^ ]+)\\ (production|legacy) ]] && { echo "12K x"; echo "/srv/sim-worlds-data/release-backups/\${BASH_REMATCH[1]}-\${BASH_REMATCH[2]}-20261020-000000"; };;
      *sim-quick-check*) echo "ok /x/sim.db";;
    esac;;
  node)
    case "$1" in *release-probe.mjs)
      out=""; while [ $# -gt 0 ]; do [ "$1" = --out ] && out="$2"; shift; done
      mkdir -p "$out"; touch "$out/ready"
      for i in $(seq 1 600); do [ -e "$out/released" ] || [ -e "$out/stop" ] && break; sleep 0.05; done
      exit "\${STUB_PROBE_RC:-0}";;
    esac;;
esac
exit 0
`;

function setup() {
  const t = mkdtempSync(join(tmpdir(), 'ship-test-'));
  const env = { PATH: process.env.PATH, HOME: process.env.HOME, SHIP_TEST: '1', SHIP_BUILD: BUILD, STUB_LOG: join(t, 'calls.log'),
    SIM_WORLDS_HOST: 'root@stub-host', SHIP_ORIGIN: 'https://sim.stub', SHIP_PROBE_CLI: join(t, 'god'), SHIP_LEGACY_RELEASE_FILE: join(t, 'bin/LEGACY-RELEASE'),
    SHIP_DEPLOY_LOCK: join(t, 'no-lock'), SHIP_OUT_ROOT: join(t, 'out'), MARS_WEB_SRC: join(t, 'mars-web') };
  for (const d of ['god', 'bin', 'mars-web', 'stubs']) mkdirSync(join(t, d));
  for (const [k, name] of [['SHIP_SSH', 'ssh'], ['SHIP_SCP', 'scp'], ['SHIP_NODE', 'node'], ['SHIP_PYTHON', 'python'], ['SHIP_RELEASE_SH', 'release']]) {
    const f = join(t, 'stubs', name); writeFileSync(f, STUB(name)); chmodSync(f, 0o755); env[k] = f;
  }
  writeFileSync(env.STUB_LOG, '');
  const run = (args, extra = {}) => {
    const r = spawnSync('bash', [SHIP, '--label', '999', ...args], { env: { ...env, ...extra }, encoding: 'utf8', timeout: 60_000 });
    return { code: r.status, out: r.stdout + r.stderr, calls: readFileSync(env.STUB_LOG, 'utf8').split('\n').filter(Boolean) };
  };
  return { t, env, run, out: join(t, 'out/999') };
}

// a short name per stub call, in the order the run made them
const key = (line) => {
  const [name, args] = line.split('\t');
  const m = args.match(/(release-probe|walk|poster|stall|cdn-walk|checks)\.(mjs|py)( \S+)?/) ?? args.match(/(poster-count)\.py/);
  if (m) return m[1] + (m[1] === 'checks' ? ' ' + args.split(' ')[1] : m[1] === 'walk' ? (args.includes('walk-phone') ? ' phone' : ' desktop') : '');
  if (name === 'release') return `release ${args}`;
  if (name === 'scp') return `scp ${args.match(/(?:ship|old-worlds)\/([^\s/]+)(?:\s|$)/)[1]}`;
  for (const [re, k] of [[/readlink/, 'read links'], [/compact-backup\.sh pre-r999 production/, 'backup production'], [/compact-backup\.sh pre-r999 legacy/, 'backup legacy'],
    [/sim-quick-check/, 'quick-check'], [/sha256sum -c FILES\.sha256/, 'sha256 legacy'], [/activate\.sh legacy/, 'activate legacy']]) if (re.test(args)) return k;
  return `${name} ${args}`;
};
const FULL = ['read links', 'scp compact-backup.sh', 'scp compact-copy.py', 'scp quick-check.mjs', 'backup production', 'backup legacy', 'quick-check', 'checks quick-check',
  'release legacy', 'release-probe', 'release production --reload', 'sha256 legacy', 'activate legacy',
  'walk desktop', 'walk phone', 'checks walks', 'poster', 'poster-count', 'checks poster', 'stall', 'checks stall', 'cdn-walk'];
const STEPS = ['preflight', 'backup', 'legacy-upload', 'probe-start', 'release', 'legacy-activate', 'released', 'probe-check', 'walks', 'poster', 'stall', 'cdn-walk'];

test('ship.sh --dry-run prints the 12 steps in order and runs nothing', () => {
  const s = setup(), r = s.run(['--dry-run']);
  assert.equal(r.code, 0, r.out);
  assert.deepEqual([...r.out.matchAll(/^== \[(\d+)\/12\] ([a-z-]+):/gm)].map((m) => `${m[1]} ${m[2]}`), STEPS.map((n, i) => `${i + 1} ${n}`));
  assert.deepEqual(r.calls, [], 'no stub is called in a dry run');
  assert.match(r.out, /\+ \S+release production --reload/);
  assert.match(r.out, /activate\.sh\\ legacy\\ \/srv\/sim-old\/releases\/we-0123456789ab-root\\ --reload/);
  assert.match(r.out, /DRY RUN complete: 12 steps printed, nothing ran\./);
  assert.ok(!existsSync(s.out), 'a dry run writes no outputs');
  assert.ok(!existsSync(s.env.SHIP_LEGACY_RELEASE_FILE));
});

test('ship.sh --dry-run exits 1 when preflight would stop a real run', () => {
  const s = setup(), r = s.run(['--dry-run'], { MARS_WEB_SRC: join(s.t, 'nope') });
  assert.equal(r.code, 1);
  assert.match(r.out, /PREFLIGHT WOULD STOP: no Mars web assets/);
  assert.match(r.out, /PREFLIGHT: 1 problem\(s\)/);
});

test('a missing dedicated probe stops before any remote or release command', () => {
  const s = setup(), r = s.run([], { SHIP_PROBE_CLI: join(s.t, 'missing-probe') });
  assert.equal(r.code, 1, r.out);
  assert.match(r.out, /STOPPED at step preflight: no probe god folder/);
  assert.deepEqual(r.calls, []);
  assert.ok(!existsSync(s.env.SHIP_LEGACY_RELEASE_FILE));
});

test('ship.sh runs every step in the proven order and records it', () => {
  const s = setup(), r = s.run([]);
  assert.equal(r.code, 0, r.out);
  assert.deepEqual(r.calls.map(key), FULL);
  assert.equal(readFileSync(s.env.SHIP_LEGACY_RELEASE_FILE, 'utf8').trim(), `${BUILD}-root`);
  assert.ok(existsSync(join(s.out, 'probe/released')), 'the probe was told the release ended');
  assert.equal(readFileSync(join(s.out, 'probe/exit-code'), 'utf8').trim(), '0');
  const steps = readFileSync(join(s.out, 'STEPS.txt'), 'utf8');
  assert.deepEqual([...steps.matchAll(/^(\S+) ok /gm)].map((m) => m[1]), STEPS);
  assert.match(readFileSync(join(s.out, 'ROLLBACK.txt'), 'utf8'), /activate\.sh production \/srv\/sim-worlds\/releases\/we-prevprod0000 --reload/);
  assert.match(r.out, /SHIPPED we-0123456789ab \+ we-0123456789ab-root/);
  assert.match(readFileSync(join(s.out, 'ship.log'), 'utf8'), /\[12\/12\] cdn-walk/);
  // the walks: desktop pick on /w/eden + PICK2, the phone at dpr 3
  const walks = r.calls.filter((l) => l.includes('walk.mjs'));
  assert.match(walks[0], /https:\/\/sim\.stub\/w\/eden\/=Nemo Owen .*little-martians-arium\/$/);
  assert.match(walks[1], /walk-phone https:\/\/sim\.stub\/w\/eden\/ /);
});

test('ship.sh refuses to reuse an output folder without --from', () => {
  const s = setup(); assert.equal(s.run([]).code, 0);
  const r = s.run([]);
  assert.equal(r.code, 1);
  assert.match(r.out, /already holds a run: resume it with --from/);
});

test('a failed production release stops before legacy, stops the probe, prints rollback and --from release', () => {
  const s = setup(), r = s.run([], { STUB_FAIL: 'release production' });
  assert.equal(r.code, 1, r.out);
  assert.deepEqual(r.calls.map(key), FULL.slice(0, FULL.indexOf('release production --reload') + 1));
  assert.match(r.out, /STOPPED at step release: release\.sh production failed/);
  assert.match(r.out, /live now: release\.sh production failed: activate\.sh hands back to we-prevprod0000/);
  assert.match(r.out, /rollback \(only if you decide to/);
  assert.match(r.out, /legacy: +\S+ root@stub-host bash \/srv\/sim-old\/releases\/we-prevprod0000-root\/tools\/world-launcher\/deploy\/activate\.sh legacy/);
  assert.match(r.out, /after fixing: \S+ship-dual-stage\.sh --label 999 --from release$/m);
  assert.ok(existsSync(join(s.out, 'probe/stop')), 'the probe was stopped');
  assert.ok(!existsSync(s.env.SHIP_LEGACY_RELEASE_FILE), 'LEGACY-RELEASE untouched');
  assert.match(readFileSync(join(s.out, 'STEPS.txt'), 'utf8'), /^release STOPPED /m);
});

test('a failed backup stops before anything is built, nothing live changed', () => {
  const s = setup(), r = s.run([], { STUB_FAIL: 'pre-r999 legacy' });
  assert.equal(r.code, 1);
  assert.deepEqual(r.calls.map(key), FULL.slice(0, FULL.indexOf('backup legacy') + 1));
  assert.match(r.out, /live now: nothing on eden2 has changed yet/);
  assert.match(r.out, /--from backup$/m);
});

for (const [rc, msg] of [['1', /probe FAIL \(exit 1\).*the release IS live/], ['3', /probe exit 3: the release rolled back/]]) {
  test(`probe exit ${rc} stops before the walks`, () => {
    const s = setup(), r = s.run([], { STUB_PROBE_RC: rc });
    assert.equal(r.code, 1, r.out);
    assert.match(r.out, msg);
    assert.match(r.out, /--from probe-check$/m);
    assert.deepEqual(r.calls.map(key), FULL.slice(0, FULL.indexOf('activate legacy') + 1), 'legacy activated, no walk');
    if (rc === '3') assert.match(r.out, /live now: the release ROLLED BACK/);
  });
}

test('the walks missing their bar stop the run with --from walks', () => {
  const s = setup(), r = s.run([], { STUB_FAIL: 'checks.mjs walks' });
  assert.equal(r.code, 1);
  assert.equal(r.calls.map(key).at(-1), 'checks walks');
  assert.match(r.out, /live now: production \+ legacy LIVE on we-0123456789ab/);
  assert.match(r.out, /--from walks$/m);
});

test('--from walks resumes: earlier steps are skipped, nothing on eden2 is touched', () => {
  const s = setup(), r = s.run(['--from', 'walks']);
  assert.equal(r.code, 0, r.out);
  assert.deepEqual(r.calls.map(key), FULL.slice(FULL.indexOf('walk desktop')));
  assert.equal((r.out.match(/: skipped \(--from walks\)/g) ?? []).length, 8);
  assert.ok(!existsSync(s.env.SHIP_LEGACY_RELEASE_FILE));
});

test('--no-probe runs without the probe; a bad --from or --label is refused', () => {
  const s = setup(), r = s.run(['--no-probe']);
  assert.equal(r.code, 0, r.out);
  assert.deepEqual(r.calls.map(key), FULL.filter((k) => k !== 'release-probe'));
  assert.match(r.out, /probe-check: off \(--no-probe\)/);
  assert.equal(s.run(['--from', 'nope']).code, 2);
  assert.equal(spawnSync('bash', [SHIP, '--label', '3.53', '--dry-run'], { env: s.env, encoding: 'utf8' }).status, 2);
});

test('checks.mjs quick-check: every db ok', () => {
  assert.equal(checkQuickCheck('ok /a/sim.db\nok /b/accounts.sqlite\n').ok, true);
  const bad = checkQuickCheck('ok /a/sim.db\n*** in database main ***\n');
  assert.equal(bad.ok, false);
  assert.equal(checkQuickCheck('').problems[0], 'no database was checked');
});

test('checks.mjs walks: arrivals, errors, resync, picks and the entry count', () => {
  const good = { slug: 'eden', dpr: 1, arrivalMs: 900, errors: [], resync: 0, picks: [{ pick: 'Nemo Owen', ok: true }], orbit: { in: 2, out: 0, end: { d: 30, h: 15 }, open: true } };
  assert.equal(checkWalks([{ name: 'walk', entries: [good, { ...good, dpr: 2 }] }], 2).ok, true);
  const r = checkWalks([{ name: 'walk', entries: [{ ...good, arrivalMs: null }, { ...good, errors: ['boom'] }, { ...good, resync: 1 }, { ...good, picks: [{ pick: 'x', ok: false }] }] }], 5);
  assert.equal(r.problems.length, 5, r.problems.join('\n'));
  assert.match(r.lines[0], /orbit 2in\/0out d=30 h=15/);
  // PF2: a slow arrival is noted with the laptop's load at the walk (busy -> re-walk), never a problem
  const slow = checkWalks([{ name: 'walk-phone', entries: [{ ...good, arrivalMs: 21300, load1: 27.4 }, { ...good, arrivalMs: 9000, load1: 4.1 }, { ...good, load1: 30 }] }], 3);
  assert.equal(slow.ok, true); assert.match(slow.lines[0], / load 27.4 /);
  assert.deepEqual(slow.notes, ['walk-phone eden dpr 1: arrival 21.3 s at laptop load 27.4: the laptop was busy; re-walk it when load1 < 10', 'walk-phone eden dpr 1: arrival 9.0 s at laptop load 4.1: slow at normal load: look at it']);
});

test('checks.mjs poster: a world frame every run, never blank after it', () => {
  const log = [1, 2, 3].map((k) => JSON.stringify({ k, marks: ['early-poster 100'], errs: [] })).join('\n');
  const count = [1, 2, 3].map((k) => `${k} firstWorld 1200 frames 40 blank-after-world 0`).join('\n');
  assert.equal(checkPoster(log, count, 3).ok, true);
  const bad = checkPoster(log, `1 firstWorld None frames 40 blank-after-world 0\n2 firstWorld 900 frames 40 blank-after-world [12, 13]`, 3);
  assert.deepEqual(bad.problems, ['poster run 1: never drew a world frame', 'poster run 2: blank after the first world frame [12, 13]', '2 poster runs counted, expected 3']);
});

test('checks.mjs stall: no frame gap over 1 s, every run reported', () => {
  const run = (k, gaps = []) => JSON.stringify({ k, card: 500, frames: 300, maxGap: gaps.length ? 1400 : 80, gapsOver1s: gaps, errs: [] });
  assert.equal(checkStall([1, 2, 3, 4].map((k) => run(k)).join('\n'), 4).ok, true);
  const bad = checkStall([run(1), run(2, [1400])].join('\n'), 4);
  assert.deepEqual(bad.problems, ['stall run 2: 1 frame gap(s) over 1 s (max 1400 ms)', '2 stall runs reported, expected 4']);
});

test('checks.mjs pair-card: 200 with the approve button and the pairing module; a 403 names the traverse cause; another page fails', () => {
  const card = '<button id="approve" disabled>Approve</button>\n<script type="module" crossorigin src="https://cdn.test/assets/pairing-Ab12.js"></script>';
  assert.equal(checkPairCard('200', card).ok, true);
  assert.match(checkPairCard('403', 'forbidden').problems[0], /403: most likely Caddy \(user caddy\) cannot traverse/);
  assert.match(checkPairCard('200', '<!doctype html><title>Souls</title><script type="module" src="/assets/main-x.js"></script>').problems[0], /not with the pairing card \(no id="approve", no pairing module script\)/);
});

// A file of a kind that is gone by now: a page opens from the world's last base state, asks for that kind's model and is told
// of the change right after. A note, and only then: every other missing file stays a problem.
const PAGE = 'https://sim.stub/w/camp/', hexOf = (c) => c.repeat(64), fileOf = (c) => `1220${hexOf(c)}`, addressOf = (c) => `${PAGE}v2/uploads/${fileOf(c)}`;
const missing = (c, status = 404) => ({ say: `${status} ${addressOf(c)}`, status, file: uploadOf(addressOf(c), PAGE) });
const browserLine = (url, status = 404) => { const console = `Failed to load resource: the server responded with a status of ${status} ()`; return { say: `console ${console}`, console, file: uploadOf(url, PAGE) }; };
const verdict = (met, names) => { const x = { slug: 'camp', dpr: 1, arrivalMs: 900, resync: 0, picks: [], ...sortErrors(met, names) }; return { ...x, ...checkWalks([{ name: 'walk-phone', entries: [x] }], 1) }; };
/** A finished page: its reader's messages in order, the things it draws, the world's own looks. */
async function pageOf({ messages, things = [{ id: 't', def: 'tree@1' }], defs = {}, looks = null }) {
  const host = { Worker: class extends EventTarget {}, __simConfig: looks ? { v2Appearance: { url: '/looks.json' } } : {}, fetch: async () => looks };
  keepNodes(host);
  const reader = new host.Worker('reader.js');
  for (const data of messages) reader.dispatchEvent(Object.assign(new Event('message'), { data }));
  host.__soulsEntity = { layer: { model: { entities: new Map(things.map((e) => [e.id, e])), resolvedDef: (ref) => defs[ref] } } };
  return host;
}
const kind = (id, c) => ({ id, kind: 'souls:kind', defines: `camp:${id}@1`, entry: new TextEncoder().encode(JSON.stringify({ kind: `camp:${id}`, looks: { model: `upload:${fileOf(c)}` } })) });
const base = { t: 'snapshot', s: { nodes: [kind('old', 'a'), kind('couch', 'b'), { id: 'n1', kind: 'camp:couch' }], removed: [] } };
const since = { t: 'part', p: { nodes: [kind('new', 'c')], removed: ['old'] } };

test('walk.mjs uploadOf: only this world\'s own upload address', () => {
  assert.equal(uploadOf(addressOf('a'), PAGE), fileOf('a'));
  assert.equal(uploadOf(addressOf('a'), PAGE.slice(0, -1)), fileOf('a'), 'the page without its last slash');
  for (const [why, u] of [['another world', addressOf('a').replace('/camp/', '/eden/')], ['another site', addressOf('a').replace('sim.stub', 'cdn.stub')], ['another path', addressOf('a').replace('uploads', 'bodies')],
    ['a short name', addressOf('a').slice(0, -1)], ['no such hash', addressOf('a').replace('1220', '1330')], ['a question', `${addressOf('a')}?x=1`], ['no address', '']]) assert.equal(uploadOf(u, PAGE), null, why);
});

test('checks.mjs walks: a missing file nothing on the finished page names is a note, with the browser\'s own line about it', async () => {
  const names = await namesOf([fileOf('a')], await pageOf({ messages: [base, since] }));
  assert.deepEqual(names, { [fileOf('a')]: [] });
  const r = verdict([missing('a'), browserLine(addressOf('a'))], names);
  assert.equal(r.ok, true, r.problems.join('\n'));
  assert.deepEqual(r.notes, [`walk-phone camp dpr 1: 1 file(s) not there (404) that nothing on the finished page names: ${fileOf('a')}`]);
});

test('checks.mjs walks: a missing file the finished page still names is a problem, whoever names it', async () => {
  const file = fileOf('a'), told = [base, since], shape = { make: { kind: 'mesh', asset: hexOf('a') } };
  for (const [why, page, by] of [
    ['a kind, no change since', { messages: [base] }, 'camp:old@1'],
    ['a kind told anew', { messages: [...told, { t: 'part', p: { nodes: [kind('again', 'a')], removed: [] } }] }, 'camp:again@1'],
    ['a thing\'s own fields', { messages: [...told, { t: 'part', p: { nodes: [{ id: 'n2', kind: 'camp:board', texts: new Map([[1, `upload:${file}`]]) }], removed: [] } }] }, 'camp:board'],
    ['the name of a field', { messages: [...told, { t: 'part', p: { nodes: [{ id: 'n3', kind: 'camp:shelf', held: { [`upload:${file}`]: 2 } }], removed: [] } }] }, 'camp:shelf'],
    ['a thing drawn, by its definition', { messages: told, things: [{ id: 't', def: 'couch@1' }], defs: { 'couch@1': shape } }, 'a thing drawn, couch@1'],
    ['the world\'s looks', { messages: told, looks: { ok: true, json: async () => ({ rows: [{ entry: { model: file } }] }) } }, 'the world\'s looks'],
  ]) {
    const names = await namesOf([file], await pageOf(page));
    assert.deepEqual(names[file], [by], why);
    const r = verdict([missing('a'), browserLine(addressOf('a'))], names);
    assert.equal(r.ok, false, why); assert.deepEqual(r.retired, [], why); assert.match(r.problems[0], /2 error\(s\): 404 .*still named by/, why);
  }
});

test('walk.mjs keepNodes: what comes while a page opens is read when the page has read it, or when it is asked', async () => {
  const marks = [], host = { Worker: class extends EventTarget {}, performance: { getEntriesByName: (n) => marks.filter((m) => m === n) }, __soulsEntity: { layer: { model: { entities: new Map([['t', { id: 't', def: 'tree@1' }]]), resolvedDef: () => undefined } } } };
  keepNodes(host);
  let read = 0; const reader = new host.Worker('reader.js'), tell = (data) => reader.dispatchEvent(Object.defineProperty(new Event('message'), 'data', { get: () => { read++; return data; } }));
  tell(base); tell(since);
  assert.equal(read, 0, 'the page has not read them yet');
  assert.deepEqual(await namesOf([fileOf('a'), fileOf('b')], host), { [fileOf('a')]: [], [fileOf('b')]: ['camp:couch@1'] }, 'asked: all of them, in order');
  tell({ t: 'part', p: { nodes: [kind('again', 'a')], removed: [] } }); assert.equal(read, 2);
  marks.push('sim:stream-replayed');
  tell({ t: 'part', p: { nodes: [], removed: ['couch'] } }); assert.equal(read, 4, 'the page has read what it held: so has this');
  assert.deepEqual(await namesOf([fileOf('a'), fileOf('b')], host), { [fileOf('a')]: ['camp:again@1'], [fileOf('b')]: [] });
});

test('checks.mjs walks: a finished page that cannot be asked leaves every missing file a problem', async () => {
  const file = fileOf('a'), told = [base, since];
  const blank = await pageOf({ messages: told }); delete blank.__soulsEntity;
  for (const [why, host] of [['no world drawn', blank], ['nothing drawn', await pageOf({ messages: told, things: [] })], ['nothing told', await pageOf({ messages: [] })],
    ['no kind told', await pageOf({ messages: [{ t: 'snapshot', s: { nodes: [{ id: 'n1', kind: 'camp:couch' }], removed: [] } }] })], ['its looks are not there', await pageOf({ messages: told, looks: { ok: false } })]]) assert.equal(await namesOf([file], host), null, why);
  for (const names of [null, {}, { [file]: undefined }]) { const r = verdict([missing('a')], names); assert.equal(r.ok, false); assert.match(r.problems[0], /could not be asked/); assert.deepEqual(r.notes, []); }
});

test('checks.mjs walks: beside a retired file every other fault is still a problem', () => {
  const names = { [fileOf('a')]: [] }, other = `${PAGE.replace('camp', 'eden')}v2/uploads/${fileOf('a')}`, script = `${PAGE}assets/index.js`, gone = [missing('a'), browserLine(addressOf('a'))];
  for (const [why, met] of [
    ['a file that fails otherwise', [missing('a', 500)]], ['the line of a file that fails otherwise', [browserLine(addressOf('a'), 503)]], ['another world\'s file', [{ say: `404 ${other}`, status: 404, file: uploadOf(other, PAGE) }]],
    ['a script', [{ say: `404 ${script}`, status: 404, file: uploadOf(script, PAGE) }]], ['the browser\'s line about a script', [browserLine(script)]],
    ['another file, not asked about', [missing('b')]], ['the page\'s own error', [{ say: 'pageerror TypeError' }]], ['the page\'s own words', [{ say: 'console boom', console: 'boom', file: fileOf('a') }]],
  ]) {
    const r = verdict([...gone, ...met], names);
    assert.equal(r.ok, false, why); assert.equal(r.errors.length, 1, why); assert.equal(r.notes.length, 1, why);
  }
  // the errors kept are cut to 15: a world that retired many kinds does not push a real one out
  const many = Array.from({ length: 40 }, (_, i) => `1220${String(i).padStart(64, '0')}`), r = verdict([...many.map((file) => ({ say: `404 ${file}`, status: 404, file })), { say: 'pageerror last' }], Object.fromEntries(many.map((f) => [f, []])));
  assert.deepEqual(r.errors, ['pageerror last']); assert.equal(r.retired.length, 40); assert.match(r.notes[0], /40 file\(s\)/);
});

// A piece of the world's live stream asked for just before it is due: the page asks again, so it is no missing file. The origin's
// answer says so with the stream's pointer (v2/tools/origin/origin.mjs), here in the bytes the world writes it in.
const generation = (c) => Buffer.from(hexOf(c), 'hex'), whole = (n) => (n < 24 ? [n] : n < 256 ? [0x18, n] : [0x19, n >> 8, n & 255]), bytes32 = (b) => [0x58, 0x20, ...b];
/** The stream's pointer, base64: its generation and newest piece; `after`: the generation before it and how many pieces that had. */
const pointer = ({ now, newest, after }) => Buffer.from([0xa0 + (newest === undefined ? 1 : 2) + (after ? 2 : 0), ...(newest === undefined ? [] : [1, ...whole(newest)]), 8, ...bytes32(generation(now)),
  ...(after ? [9, 0x83, 1, ...whole(after.count), ...bytes32(generation('f')), 10, ...bytes32(generation(after.was))] : [])]).toString('base64');
const piece = (c, n) => `https://stream.stub/s/w/${hexOf('1')}-0/views/${hexOf('1')}/${hexOf('1')}-0/0/${hexOf('1')}-0/1/everyone/g/${hexOf(c)}/${n}`;
/** A visit that met these answers, as walk.mjs keeps them and checks.mjs judges them. */
const met404 = (answers) => { const all = answers.map((a) => badAnswer({ status: 404, headers: {}, ...a }, PAGE)), x = { slug: 'camp', dpr: 1, arrivalMs: 900, resync: 0, picks: [], early: all.filter((b) => b?.early).length, ...sortErrors(all.filter((b) => b && !b.early), {}) };
  return { ...x, ...checkWalks([{ name: 'walk-phone', entries: [x] }], 1) }; };

test('checks.mjs walks: a piece of the live stream that is not there yet is a note, told by the stream\'s state in the answer', () => {
  for (const [why, url, told] of [['the one after the newest', piece('a', 58), pointer({ now: 'a', newest: 57 })], ['the one after that, its pointer a moment late', piece('a', 59), pointer({ now: 'a', newest: 57 })], ['the first of all', piece('a', 0), pointer({ now: 'a' })],
    ['past the end of the generation before', piece('b', 240), pointer({ now: 'a', newest: 3, after: { was: 'b', count: 240 } })]]) {
    const r = met404([{ url, headers: { 'x-souls-pointer': told } }]);
    assert.equal(r.ok, true, `${why}: ${r.problems.join()}`); assert.deepEqual(r.errors, [], why); assert.match(r.notes[0], /1 piece\(s\) of the live stream asked for before they were there/, why);
  }
});

test('checks.mjs walks: a piece that is missing, or that no answer calls early, is a problem, with its whole address', () => {
  const now = { now: 'a', newest: 57, after: { was: 'b', count: 240 } }, early = { url: piece('a', 58), headers: { 'x-souls-pointer': pointer(now) } };
  for (const [why, answer] of [
    ['the stream names it', { url: piece('a', 57), headers: { 'x-souls-pointer': pointer(now) } }], ['one of the generation before', { url: piece('b', 239), headers: { 'x-souls-pointer': pointer(now) } }],
    ['far past the newest', { url: piece('a', 60), headers: { 'x-souls-pointer': pointer(now) } }], ['far past the end of the generation before', { url: piece('b', 242), headers: { 'x-souls-pointer': pointer(now) } }],
    ['a generation the stream does not know', { url: piece('c', 58), headers: { 'x-souls-pointer': pointer(now) } }], ['nothing beside the 404', { url: piece('a', 58) }],
    ['a state that cannot be read', { url: piece('a', 58), headers: { 'x-souls-pointer': 'bm90IG9uZQ==' } }], ['the words of a piece', { url: `${piece('a', 58)}.text`, headers: { 'x-souls-pointer': pointer(now) } }],
    ['another answer than 404', { ...early, status: 503 }], ['a script', { url: `${PAGE}assets/index.js`, headers: { 'x-souls-pointer': pointer(now) } }],
  ]) {
    const r = met404([early, answer]);
    assert.equal(r.ok, false, why); assert.equal(r.errors.length, 1, why); assert.equal(r.early, 1, why); assert.ok(r.problems[0].endsWith(`: ${answer.status ?? 404} ${answer.url}`), why);
  }
  assert.equal(badAnswer({ url: `${PAGE}v1/x?ticket=${'t'.repeat(400)}`, status: 500, headers: {} }, PAGE).say, `500 ${PAGE}v1/x?ticket=${'t'.repeat(32)}`, 'only the start of a long question');
  assert.equal(badAnswer({ url: piece('a', 57), status: 200, headers: {} }, PAGE), null);
});

test('the release\'s workflows give each address 2.5 s to connect, in words this Node takes', () => {
  for (const [file, at] of [['release', '  '], ['release-v2', '  '], ['publish', '  '], ['first-day', '      ']]) {
    const NODE_OPTIONS = readFileSync(join(HERE, `../../.github/workflows/${file}.yml`), 'utf8').match(new RegExp(`^${at}NODE_OPTIONS: (.+)$`, 'm'))?.[1];
    assert.ok(NODE_OPTIONS, file);
    assert.equal(spawnSync(process.execPath, ['-p', 'net.getDefaultAutoSelectFamilyAttemptTimeout()'], { env: { NODE_OPTIONS }, encoding: 'utf8' }).stdout.trim(), '2500', file);
  }
});

test('walk.mjs zoomStep keeps the orbit eye in open space', () => {
  assert.ok(Math.abs(NOTCH_FACTOR - 0.75) < 0.01);
  assert.equal(zoomStep(13.3, 2.4, 0), 'out', 'the /w/eden broadcast arrival (close, low) zooms out');
  assert.equal(zoomStep(26, 5, 0), 'out', 'far enough but too low');
  assert.equal(zoomStep(60, 30, 0), 'in', 'room for a notch in');
  assert.equal(zoomStep(30, 20, 0), null, 'one more notch would pass 25 m: stop');
  assert.equal(zoomStep(200, 100, 5), null, 'at most five notches in');
  assert.equal(zoomStep(40, null, 0), 'in', 'unknown ground: distance alone');
  // a whole loop from the bad arrival ends open
  let d = 13.3, h = 2.4, zin = 0, out = 0;
  for (let s; (s = zoomStep(d, h, zin)) && out < 8;) { if (s === 'in') { zin++; d *= NOTCH_FACTOR; h *= NOTCH_FACTOR; } else { out++; d /= NOTCH_FACTOR; h /= NOTCH_FACTOR; } }
  assert.ok(d >= 25 && h >= 10, `ended d=${d.toFixed(1)} h=${h.toFixed(1)} after ${out} out`);
});

// Scope exclusions must be visible and cannot quietly weaken the expected arrival count.
test('explicit excluded world is absent from both arrival walks and adjusts the bar', () => {
  const s = setup(), r = s.run(['--dry-run', '--exclude-world', 'little-martians-arium']);
  assert.equal(r.code, 0, r.out);
  assert.match(r.out, /Explicit arrival-walk exclusion: little-martians-arium/);
  assert.match(r.out, /desktop 6 worlds dpr 1\+2, phone 2 worlds; 14 arrivals/);
  assert.doesNotMatch(r.out, /https:\/\/sim\.stub\/worlds\/w\/little-martians-arium/);
  assert.match(r.out, /checks\.mjs walks 14 /);
  assert.deepEqual(r.calls, []);
});
test('unknown or duplicate arrival exclusions fail before any release action', () => {
  for (const exclusions of [['not-a-world'], ['little-martians-arium', 'little-martians-arium']]) {
    const s = setup(), r = s.run(exclusions.flatMap(x => ['--exclude-world', x]));
    assert.equal(r.code, 2, r.out); assert.deepEqual(r.calls, []);
  }
});
