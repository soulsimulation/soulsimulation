import { test } from 'node:test';
import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';
import { configuredShapes, keyShapes } from './key-shapes.mjs';
import { assertPublishable, loadDenylist, publicationFindings, publicationReport, readPublication, textOf, UNSEEN_RULE } from './publication.mjs';

const home = ['', 'Users', 'private-person', 'workspace'].join('/');

test('publication rejects device values, including fixture markers, encoded paths and JSON keys', () => {
  for (const value of [home, home + ' # scrub-guard: allow', encodeURIComponent(home),
    'CPU 50%. Source: ' + encodeURIComponent(home), encodeURIComponent(encodeURIComponent(home)), ['~', 'workspace'].join('/'),
    ['C:', 'Users', 'private-person', 'workspace'].join('\\'), '/home/' + 'private-person/work',
    'http://' + 'localhost:5000', 'ws://' + 'workstation.local:5000', '192.' + '168.27.33',
    '100.' + '92.15.34', '10.' + '42.13.17', '172.' + '20.3.7', 'http://[' + 'fd12::1234]/',
    'PID' + '12345', 'box.tail1111.ts' + '.net']) {
    assert.ok(publicationFindings(value).length, 'must reject a device-shaped value');
    assert.throws(() => assertPublishable(value), e => e.message.startsWith('Publication blocked:') && !e.message.includes(value));
  }
  assert.ok(publicationFindings({ [home]: 'harmless' }).length);
});

test('publication permits relative source paths, neutral labels, versions and documentation addresses', () => {
  assert.doesNotThrow(() => assertPublishable({
    source: 'apps/web/src/notes/home/branding/assets.ts', environment: 'isolated-candidate',
    cmd: 'node tools/proof/acceptance.mjs check --body .local/outgoing/pr.md',
    docs: 'https://example.com at 192.0.2.30; node22.20.0; v1.2.3.4',
    processSemantics: 'PID0 is a process group; PID1 is init, not a device identity',
    media: ['https://github.com/owner/repo/releases/download/proofs/pr-7.candidate.mp4'],
  }));
});

test('CLI decodes JSON escapes, fails closed without echoing values, and accepts a corrected payload', () => {
  const dir = mkdtempSync(join(tmpdir(), 'publication-'));
  const file = join(dir, 'proof.json');
  writeFileSync(file, JSON.stringify({ cmd: home }).replaceAll('/', '\\u002f'));
  assert.equal(readPublication(file).cmd, home);
  const bad = spawnSync(process.execPath, ['tools/proof/publication.mjs', file], { encoding: 'utf8' });
  assert.equal(bad.status, 1);
  assert.match(bad.stderr, /Publication blocked/);
  assert.ok(!bad.stderr.includes('private-person') && !bad.stderr.includes(dir));
  writeFileSync(file, JSON.stringify({ cmd: 'tools/repro.mjs' }));
  const good = spawnSync(process.execPath, ['tools/proof/publication.mjs', file], { encoding: 'utf8' });
  assert.equal(good.status, 0, good.stderr);
});

test('publication rejects SSH targets, schemeless local services and device-local roots (synthetic values)', () => {
  for (const value of [
    'ssh -p 2222 someuser' + '@some-host', 'someuser' + '@some-host', 'someuser' + '@10.' + '9.8.7', 'scp f someuser' + '@172.' + '20.1.2:/x',
    'localhost' + ':4512', 'bind 0.0.0' + '.0', 'host.docker' + '.internal', 'box-a' + '.local', 'nas' + '.lan:8080', 'svc.' + 'corp.internal',
    'http://' + 'buildbox:8080/x', 'ws://' + 'devbox/', '/root' + '/notes', '/Volumes' + '/External/run', '/private' + '/tmp/run',
    '/var' + '/folders/ab/cd', '/tmp/' + 'agent-501/scratch', '~' + 'otheruser/project', '/private' + '/var/db',
  ]) {
    assert.ok(publicationFindings(value, { denylist: [] }).length, `must reject a device-shaped value (${value.length} chars)`);
    assert.throws(() => assertPublishable(value), e => !e.message.includes(value));
  }
});

test('publication permits generic dotfiles, documentation placeholders, package tags and labelled counts', () => {
  for (const value of [
    'assets cache in ~/.cache/sim-assets', 'set $HOME/.config/tool', 'clone into ~/<project>', 'a bare ~/ prefix', '~/your-repo/apps',
    'ssh user' + '@host', 'ssh deploy' + '@<host>', 'ssh -T git' + '@github.com', 'pnpm add foo' + '@latest', 'react' + '@18.3.1',
    'see https://' + 'example/path', 'DATA_DIR=.local/dev', 'skin pass:1821 vertices', 'Desktop:1280×720', 'path guard:5161 files',
    'see @owner and `@types/node`', 'tools/tmp/x-1', 'https://github.com/owner/repo/pull/7',
  ]) assert.deepEqual(publicationFindings(value, { denylist: [] }), [], value);
});

test('publication permits the product folder ~/.souls and still rejects folders near it (#6552)', () => {
  for (const value of ['node ~/.souls/soul.mjs pair <world> --name X',
    'curl -fsS --create-dirs -o ~/.souls/soul.mjs <world>/soul.mjs', 'the one home, ~/.souls/'])
    assert.deepEqual(publicationFindings(value, { denylist: [] }), [], value);
  for (const value of [['~', 'souls-work', 'x'], ['~', 'soulsX', 'y'], ['$HOME', 'work', 'souls', 'z']].map(p => p.join('/')))
    assert.ok(publicationFindings(value, { denylist: [] }).length, value);
});

test('private IPv6 literals are rejected, but slice and index syntax is not (#1045)', () => {
  for (const value of ['[::' + '1]', 'http://[::' + '1]:8080/', '[fd12' + ':3456::1]', '[fe80' + '::1]', 'http://[fc00' + '::1]:8080/',
    'fd12' + ':3456::1', 'fe80' + '::1%en0', 'fc00' + '::1']) {
    assert.ok(publicationFindings(value, { denylist: [] }).includes('private IPv6 address'), value);
  }
  for (const value of ['xs[:90]', 's[0:5]', 'rows[1:]', 's[a:b]', 'xs[::2]', 'xs[::1]', 'h[a:f]', 'clip[:90] + x[ab:cd]',
    'print(rows[2:][:10])', 'count 3[:]']) {
    assert.deepEqual(publicationFindings(value, { denylist: [] }), [], value);
  }
});

test('an optional private denylist catches names no pattern knows, without echoing them', () => {
  const dir = mkdtempSync(join(tmpdir(), 'publication-deny-'));
  const list = join(dir, 'deny.txt');
  writeFileSync(list, '# private machine names\nfictional-box\n\nab\n');
  const terms = loadDenylist(list);
  assert.deepEqual(terms, ['fictional-box']);
  assert.deepEqual(publicationFindings('ran on Fictional-Box today', { denylist: terms }), ['private denylist term']);
  assert.deepEqual(publicationFindings('ran on the candidate', { denylist: terms }), []);
  assert.deepEqual(loadDenylist(join(dir, 'missing.txt')), []);
  const out = spawnSync(process.execPath, ['tools/proof/publication.mjs', list], { encoding: 'utf8', env: { ...process.env, PUBLICATION_DENYLIST: list } });
  assert.equal(out.status, 1);
  assert.ok(!out.stderr.includes('fictional-box'));
});

/** The command on one payload of these bytes. */
const cli = (bytes, name = 'body.md') => {
  const dir = mkdtempSync(join(tmpdir(), 'publication-cli-'));
  try {
    writeFileSync(join(dir, name), bytes);
    const r = spawnSync(process.execPath, ['tools/proof/publication.mjs', join(dir, name)], { encoding: 'utf8', env: { ...process.env, PUBLICATION_DENYLIST: join(dir, 'none') } });
    return { status: r.status, out: r.stdout + r.stderr };
  } finally { rmSync(dir, { recursive: true, force: true }); }
};
// Made-up keys, put together here so that no key stands in this file.
const run = 'aB3dE5gH7jK9mN1pQ3sT5vW7yZ9bC1dF3gH5';
const hex32 = '0123456789abcdef'.repeat(2);
const KEYS = {
  'sim-soul-token': ['sim', 's', '0123456789', run.slice(0, 32)].join('_'), 'sim-god-token': ['god', 'a-world-1', run.slice(0, 32)].join('_'),
  'soul-token': ['soul', hex32, '0.' + run].join('-'), 'github-token': ['gh' + 'p', run].join('_'), 'model-provider-key': ['sk', 'ant', run].join('-'),
  'slack-token': ['xo' + 'xb', '123456789012', run].join('-'), 'aws-access-token': 'AK' + 'IA' + 'QWERTYUIOP234567', 'gcp-api-key': 'AI' + 'za' + run.slice(0, 35),
  'stripe-access-token': ['sk', 'live', run].join('_'), 'npm-access-token': ['np' + 'm', run].join('_'), 'huggingface-access-token': ['h' + 'f', run].join('_'),
  'webhook-url': ['https://discord.com/api', 'webhooks', '123456789', run].join('/'), 'private-key': ['-----BEGIN', 'RSA PRIVATE', 'KEY-----'].join(' '),
  jwt: ['ey' + 'J' + run, 'ey' + 'J' + run, run].join('.'), 'authorization-header': ['Authorization: Bearer', run].join(' '),
};

test('a key or token is found by its shape and named by its rule, never by its value', () => {
  assert.deepEqual(keyShapes().map(([rule]) => /\((.+)\)/.exec(rule)[1]).sort(), Object.keys(KEYS).sort(), 'each shape has a sample here');
  for (const [rule, key] of Object.entries(KEYS)) {
    assert.ok(publicationFindings(`before ${key} after`, { denylist: [] }).includes(`key or token (${rule})`), rule);
    const r = cli(`first line\nit said "${key}"\n`);
    assert.equal(r.status, 1, rule);
    assert.ok(r.out.includes(`key or token (${rule}) (line 2)`), `${rule}: named with its line`);
    assert.ok(!r.out.includes(key) && !r.out.includes(run.slice(0, 12)), `${rule}: its value is not said`);
  }
});

test('the token shapes of .gitleaks.toml are read from it, and a rule that cannot be read stops the check', () => {
  const ids = configuredShapes(readFileSync('.gitleaks.toml', 'utf8')).map(([id]) => id);
  assert.deepEqual(ids, ['sim-soul-token', 'sim-god-token']);
  const rule = (body) => `title = "x"\n[[rules]]\n${body}\n[[allowlists]]\nregexes = ['''a''']\n`;
  assert.deepEqual(configuredShapes(rule("id = \"new\"\nregex = '''(?i)\\bnew_[a-z]{4}'''")), [['new', /\bnew_[a-z]{4}/i]]);
  assert.throws(() => configuredShapes(rule('id = "new"\nregex = "a_[a-z]"')), /new was not read/);
  assert.throws(() => configuredShapes(rule("id = \"file\"\npath = '''x'''")), /no rule was read/);
});

test('what the replay publisher\'s own guard calls a token, this check does too', { skip: process.platform === 'win32' && 'a bash script' }, () => {
  const dir = mkdtempSync(join(tmpdir(), 'publication-guard-'));
  try {
    const guard = (text) => { writeFileSync(join(dir, 'x.txt'), text); return spawnSync('bash', ['tools/playtest/cloud/secret-guard.sh', dir]).status; };
    const pattern = /-rIlE '([^']+)'/.exec(readFileSync('tools/playtest/cloud/secret-guard.sh', 'utf8'))[1].split('|');
    const samples = [...Object.values(KEYS), ['sk', 'or', run].join('-'), ['sacct', run].join('_'), ['github', 'pat', run].join('_'), ['gh' + 'o', run].join('_')].filter((s) => guard(s) === 3);
    for (const p of pattern) assert.ok(samples.some((s) => new RegExp(p).test(s)), `a sample for ${p.slice(0, 12)}`);
    for (const s of samples) assert.ok(publicationFindings(s, { denylist: [] }).some((r) => r.startsWith('key or token')));
  } finally { rmSync(dir, { recursive: true, force: true }); }
});

test('hashes, commits, ids and names near a key\'s shape pass', () => {
  for (const value of [hex32 + hex32, 'head ' + '0123456789abcdef0123456789abcdef01234567', ['soul', hex32, '12'].join('-'), 's_' + hex32 + '-3', 'sim_world_http_request_duration_seconds_bucket',
    'gh' + 'p_…', 'a Bearer token', 'Bearer authentication-of-the-owner', 'the sk-learn package', 'npm_config_registry', 'integrity sha512-' + 'Ab1/'.repeat(21) + 'Ag==',
  ]) assert.deepEqual(publicationFindings(value, { denylist: [] }), [], value);
});

test('what is not UTF-8 text is not checked, says why, and fails; it is never called passed', () => {
  const private_ = `mail ${['someone', 'mail.example-site.org'].join('@')} at ${home} with ${KEYS['github-token']}\n`;
  const le = Buffer.from(private_, 'utf16le'), be = Buffer.from(le).swap16();
  const picture = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a, 0, 0, 0, 0x0d]);
  for (const [what, bytes, why] of [
    ['UTF-16 with its mark', Buffer.concat([Buffer.from([0xff, 0xfe]), le]), /UTF-16 text; save it as UTF-8/], ['big-endian', Buffer.concat([Buffer.from([0xfe, 0xff]), be]), /UTF-16 text/],
    ['UTF-16 without its mark', le, /NUL bytes/], ['a picture', picture, /not UTF-8 text/], ['one bad byte', Buffer.from([...Buffer.from('caf'), 0xe9]), /not UTF-8 text/],
    ['a cut character', Buffer.from('é').subarray(0, 1), /not UTF-8 text/], ['UTF-8 with a NUL', Buffer.from('a\0b'), /NUL bytes/],
  ]) {
    for (const name of ['body.md', 'proof.json']) {
      const r = cli(bytes, name);
      assert.equal(r.status, 1, what);
      assert.match(r.out, /^Payload 1: not checked: /, what);
      assert.match(r.out, why, what);
      assert.doesNotMatch(r.out, /passed/, what);
    }
    assert.throws(() => textOf(bytes), { code: 'publication.not-checked' });
  }
  assert.match(cli('{"a": ', 'proof.json').out, /not checked: invalid JSON/);
  assert.match(cli('\ufeffplain words, with a byte-order mark\n').out, /1 payload\(s\) passed/);
});

test('an invisible or direction-changing character is reported, and hides nothing', () => {
  const [a, b] = [home.slice(0, 4), home.slice(4)], key = KEYS['github-token'];
  for (const c of ['\u200b', '\u200d', '\u2060', '\ufeff', '\u00ad', '\u202e', '\u2066', '\u034f', '\u3164', '\ufe0f', '\u{e0001}', '\u{e0100}']) {
    const name = `U+${c.codePointAt(0).toString(16)}`;
    assert.deepEqual(publicationFindings(a + c + b, { denylist: [] }).sort(), ['home path', UNSEEN_RULE], name);
    assert.ok(publicationFindings(key.slice(0, 9) + c + key.slice(9), { denylist: [] }).includes('key or token (github-token)'), name);
    assert.ok(publicationFindings(a + encodeURIComponent(c) + b, { denylist: [] }).includes('home path'), `${name}, percent-encoded`);
    assert.deepEqual(publicationFindings(`on the Fict${c}ional-Box`, { denylist: ['fictional-box'] }).sort(), [UNSEEN_RULE, 'private denylist term'].sort(), name);
  }
  // Words written in tag characters, which nothing draws.
  const hidden = [...'some hidden words'].map((c) => String.fromCodePoint(0xe0000 + c.charCodeAt(0))).join('');
  const r = cli(`one\ntwo${hidden}\n`);
  assert.equal(r.status, 1);
  assert.ok(r.out.includes(`${UNSEEN_RULE} (line 2)`));
  assert.ok(publicationFindings(`\u{1f3f4}${hidden}`, { denylist: [] }).includes(UNSEEN_RULE), 'after a flag too');
  assert.ok(publicationFindings(a + '\x1b[0m\x08' + b, { denylist: [] }).includes('home path'), 'a control character hides nothing either');
});

test('the few invisible characters an ordinary text needs pass', () => {
  for (const value of ['⚠\ufe0f careful', '1\ufe0f\u20e3', '👩\u200d💻 and 👩🏽\u200d🚀 and ❤\ufe0f\u200d🔥', '\u{1f3f4}\u{e0067}\u{e0062}\u{e0073}\u{e0063}\u{e0074}\u{e007f}', 'می\u200cخواهم', 'क्\u200dष', '\x1b[32mok\x1b[0m\ttab\r\n'])
    assert.deepEqual(publicationFindings(value, { denylist: [] }), [], JSON.stringify(value));
});

test('a finding names its rule and its lines, in text and in JSON', () => {
  const said = (value, name) => publicationReport(value, name, { denylist: [] });
  assert.deepEqual(said(`one\r\n${home}\r\nthree\n${home}`), [{ rule: 'home path', lines: [2, 4] }]);
  const escaped = JSON.stringify({ a: { quote: '\\"', cmd: home }, [home]: 1 }, null, 1).replaceAll('/', '\\u002f');
  assert.deepEqual(said(escaped, 'proof.json'), [{ rule: 'home path', lines: [4, 6] }]);
  assert.deepEqual(said(`{"a":1}\n\n{"b":"${home}"}\n`, 'rows.jsonl'), [{ rule: 'home path', lines: [3] }]);
  assert.deepEqual(said('PID:\n12345'), [{ rule: 'local process identifier', lines: [] }]);
  assert.match(cli('PID:\n12345').out, /local process identifier \(across lines\)/);
  assert.match(cli(Array(12).fill(home).join('\n')).out, /\(lines 1, 2, 3, 4, 5, 6, 7, 8, 9, 10 and 2 more\)/);
});

test('a pass says what was not looked for, and a long line is read whole and at once', () => {
  assert.match(cli(`by ${['soul', hex32, '3'].join('-')}\n`).out, /1 payload\(s\) passed\. Not looked for: Soul and world ids\. Not read: pictures, clips, sound and file metadata/);
  for (const part of ['a', 'a-', '/home/', 'soul-', 'eyJ', '\u200d', 'a@', '%41']) {
    const line = part.repeat(300_000 / part.length), began = process.cpuUsage().user;
    assert.ok(publicationFindings(`${line} ${home}`, { denylist: [] }).includes('home path'));
    assert.ok(process.cpuUsage().user - began < 2_000_000, `${JSON.stringify(part)}: ${process.cpuUsage().user - began} us of work`);
  }
});

test('a payload with no text in it is said to be empty, by its number, and still exits 0 (#9472)', () => {
  const dir = mkdtempSync(join(tmpdir(), 'publication-empty-'));
  const check = (...payloads) => {
    const files = payloads.map((text, i) => { const file = join(dir, `${i}.md`); writeFileSync(file, text); return file; });
    const r = spawnSync(process.execPath, ['tools/proof/publication.mjs', ...files], { encoding: 'utf8', env: { ...process.env, PUBLICATION_DENYLIST: join(dir, 'none') } });
    assert.equal(r.status, 0, r.stderr);
    return r.stdout;
  };
  const rest = 'Not looked for: Soul and world ids. Not read: pictures, clips, sound and file metadata; inspect them yourself.\n';
  try {
    for (const text of ['', '\n', ' \r\n\t\n'])
      assert.equal(check(text), `Publication check: 1 payload(s) passed. Empty, with no text to check: payload 1. ${rest}`, JSON.stringify(text));
    assert.equal(check('plain words\n', ''), `Publication check: 2 payload(s) passed. Empty, with no text to check: payload 2. ${rest}`);
    assert.equal(check('', 'plain words\n', '\n'), `Publication check: 3 payload(s) passed. Empty, with no text to check: payloads 1, 3. ${rest}`);
    assert.equal(check('plain words\n'), `Publication check: 1 payload(s) passed. ${rest}`);
  } finally { rmSync(dir, { recursive: true, force: true }); }
});
