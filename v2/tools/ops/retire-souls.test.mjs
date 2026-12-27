// retire-souls.mjs against a stand-in for the directory (#10952): what it asks, says and writes. What the directory
// judges is tested in v2/crates/directoryd/src/pairing/souls/retire_list.rs, and the whole way on a running world in
// tests/retire-souls.test.mjs.
//   node --test v2/tools/ops/retire-souls.test.mjs
import assert from 'node:assert/strict';
import { existsSync } from 'node:fs';
import { chmod, mkdtemp, readFile, rm, stat, writeFile } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { after, test } from 'node:test';
import { run } from './retire-souls.mjs';

// Assembled, so that no address stands in the text.
const here = ['127', 0, 0, 1].join('.'), direct = `http://${here}:7310`, account = 'acct_of-somebody';
const id = (n) => `soul-${String(n).repeat(32)}-0`;
const dir = await mkdtemp(join(tmpdir(), 'retire-souls-'));
after(() => rm(dir, { recursive: true }));
// The account's id, in a file of its owner's alone.
const file = join(dir, 'account'), of = ['--account', file];
await writeFile(file, `${account}\n`, { mode: 0o600 });

/** A directory with Souls 1 and 2 of the account and 3 of somebody else's; `answer` in place of a confirmed one's. */
function directory(answer) {
  const sent = [];
  const request = async (url, options) => {
    const body = JSON.parse(options.body);
    sent.push({ url: String(url), ...body });
    if (body.confirm && answer) return answer();
    const souls = body.souls.map((soul) => ({ soul, name: `Soul ${soul[5]}`, world: 'eden', paired: 1_800_000_000, connected: soul === id(1), refused: soul === id(3) ? 'not-yours' : null }));
    const bad = souls.some((s) => s.refused);
    return { ok: !bad, status: bad ? 409 : 200, json: async () => (bad ? { refused: 'list-refused', souls } : { ok: true, retired: body.confirm === true, pending: [], souls }) };
  };
  return { sent, request };
}

test('without --yes it shows names, worlds and when, asks for no change and never says the account', async () => {
  const { sent, request } = directory();
  const { ok, text } = await run([...of, id(1), id(2), '--directory', direct], request);
  assert.equal(ok, true);
  assert.deepEqual(sent, [{ url: `${direct}/v1/pair/operator/retire-list`, account, souls: [id(1), id(2)], confirm: false }]);
  assert.match(text, /^2 Souls of this account would be retired/);
  assert.match(text, new RegExp(`Soul 1  eden  last paired 2027-01-15 08:00 UTC  an agent is connected  ${id(1)}`));
  assert.match(text, /Nothing was changed/);
  assert.ok(!text.includes(account));
});

test('with --yes it shows the list, writes it down, retires it and writes that down', async () => {
  const { sent, request } = directory(), record = join(dir, 'done');
  let seen;
  const watched = async (url, options) => { if (JSON.parse(options.body).confirm) seen = await readFile(record, 'utf8'); return request(url, options); };
  const { ok, text } = await run([...of, id(1), id(2), '--directory', direct, '--yes', '--record', record], watched);
  assert.equal(ok, true);
  assert.match(text, /^Retired 2 Souls/);
  assert.deepEqual(sent.map((s) => s.confirm), [false, true]);
  assert.match(seen, /about_to_retire/, 'the record holds the list before anything is retired');
  const lines = (await readFile(record, 'utf8')).trim().split('\n').map((l) => JSON.parse(l));
  assert.deepEqual([lines.length, lines[0].about_to_retire.map((s) => s.name), lines[1].retired], [2, ['Soul 1', 'Soul 2'], [id(1), id(2)]]);
  assert.ok(!JSON.stringify(lines).includes(account) && !text.includes(account));
  assert.equal((await stat(record)).mode & 0o777, 0o600);
  // An existing record is never written over, and nothing is retired then.
  await assert.rejects(run([...of, id(1), '--directory', direct, '--yes', '--record', record], request), /EEXIST/);
  assert.equal(sent.filter((s) => s.confirm).length, 1);
});

test('one Soul of another account refuses the list: no change is asked for and no record is made', async () => {
  const { sent, request } = directory(), record = join(dir, 'refused');
  for (const more of [[], ['--yes', '--record', record]]) {
    const { ok, text } = await run([...of, id(1), id(3), '--directory', direct, ...more], request);
    assert.equal(ok, false);
    assert.match(text, /^REFUSED, the whole list\. Nothing was changed: 1 of 2 may not go/);
    assert.match(text, /REFUSED not-yours: is another account's/);
  }
  assert.ok(sent.every((s) => s.confirm === false));
  assert.equal(existsSync(record), false);
});

const answers = (body, status = 200) => () => ({ ok: status < 400, status, json: async () => body });
const one = [{ soul: id(1), name: 'Soul 1', world: 'eden', paired: null, connected: false, refused: null }];

test('the list names the approved pairings whose key nobody has collected, and that they are cancelled', async () => {
  for (const [uncollected, says] of [[1, /1 approved pairing with a key nobody has collected {2}soul-/], [2, /2 approved pairings with a key/]]) {
    const { ok, text } = await run([...of, id(1), '--directory', direct], async () => answers({ ok: true, retired: false, pending: [], souls: [{ ...one[0], uncollected }] })());
    assert.equal(ok, true);
    assert.match(text, says);
    assert.match(text, /An approved pairing whose key nobody has collected is cancelled\./);
  }
});

test('a Soul that changed hands after the list was shown: refused, and the record says so', async () => {
  const record = join(dir, 'hands'), taken = [{ ...one[0], refused: 'not-yours' }];
  const { ok, text } = await run([...of, id(1), '--directory', direct, '--yes', '--record', record], directory(answers({ refused: 'list-refused', souls: taken }, 409)).request);
  assert.equal(ok, false);
  assert.match(text, /^REFUSED, the whole list/);
  const lines = (await readFile(record, 'utf8')).trim().split('\n').map((l) => JSON.parse(l));
  assert.deepEqual([lines.length, lines[1].refused[0].refused, lines[1].retired], [2, 'not-yours', undefined]);
});

test('a world that did not take them is named, the command fails, and --check asks until none is left', async () => {
  const record = join(dir, 'pending');
  const { ok, text } = await run([...of, id(1), '--directory', direct, '--yes', '--record', record], directory(answers({ ok: true, retired: true, pending: ['eden', 'mars'], souls: one })).request);
  assert.equal(ok, false);
  assert.match(text, /^Retired 1 Souls in the directory[^]*PENDING: retired in the directory, not yet taken by world eden\.\nPENDING:.*world mars\./);
  assert.match(await readFile(record, 'utf8'), /"pending":\["eden","mars"\]/);
  for (const [pending, good, says] of [[['mars'], false, /world mars\./], [[], true, /Every world's files are written/]]) {
    const sent = [];
    const got = await run([...of, id(1), '--directory', direct, '--check'], async (_, options) => { sent.push(JSON.parse(options.body)); return answers({ ok: true, retired: true, pending, souls: one })(); });
    assert.deepEqual(sent, [{ account, souls: [id(1)], check: true }]);
    assert.equal(got.ok, good);
    assert.match(got.text, says);
  }
  const not = await run([...of, id(1), '--directory', direct, '--check'], async () => answers({ refused: 'list-refused', souls: [{ ...one[0], refused: 'not-retired' }] }, 409)());
  assert.equal(not.ok, false);
  assert.match(not.text, /REFUSED not-retired/);
});

test('nothing is called retired without the directory\'s plain word, and no answer is written down as not known', async () => {
  let k = 0;
  for (const [answer, why] of [
    [() => { throw new Error('fetch failed'); }, /fetch failed: it is not known/],
    [answers({ refused: 'store' }, 500), /store: it is not known/],
    [answers({ ok: true, souls: one }), /did not say that they are retired/],
    [answers({ ok: true, retired: false, pending: [], souls: one }), /did not say that they are retired/],
    [answers({ ok: true, retired: 'true', pending: [], souls: one }), /did not say that they are retired/],
    [answers({ ok: true, retired: true, souls: one }), /did not say that they are retired/],
  ]) {
    const record = join(dir, `unknown-${++k}`);
    await assert.rejects(run([...of, id(1), '--directory', direct, '--yes', '--record', record], directory(answer).request), why);
    assert.match(await readFile(record, 'utf8'), /about_to_retire[^]*"retired":"not known"/);
  }
});

test('it asks this machine only, needs a record for --yes, and takes nothing it does not know', async () => {
  const none = async () => assert.fail('nothing is asked');
  for (const origin of ['https://soul.game', 'http://example.com', `${direct}/x`, `http://a:b@${here}:7310`]) {
    await assert.rejects(run([...of, id(1), '--directory', origin], none), /operator\.direct-only/, origin);
  }
  for (const args of [[], of, [...of, id(1)], [id(1), '--directory', direct], [id(1), '--directory', direct, '--account'], [...of, id(1), '--directory'], [...of, id(1), '--directory', direct, '--yes'],
    [...of, id(1), '--directory', direct, '--record', join(dir, 'x')], [...of, id(1), '--directory', direct, '--force'],
    [...of, id(1), '--directory', direct, '--check', '--yes', '--record', join(dir, 'x')]]) {
    await assert.rejects(run(args, none), /^Error: Use retire-souls/, args.join(' '));
  }
  await assert.rejects(run([...of, ...Array(51).fill(id(1)), '--directory', direct], none), /^Error: list-size: 51 Souls, and one list takes at most 50/);
  const inside = new URL('./a-record', import.meta.url).pathname;
  await assert.rejects(run([...of, id(1), '--directory', direct, '--yes', '--record', inside], none), /operator\.record-in-repo/);
});

test('the account is read from a file of its owner\'s alone: any other is refused, unsaid, and nothing is asked', async () => {
  const none = async () => assert.fail('nothing is asked');
  const refused = async (at, why) => {
    const e = await run(['--account', at, id(1), '--directory', direct], none).then(() => assert.fail('taken'), (e) => e);
    assert.match(e.message, why);
    assert.ok(!e.message.includes('of-somebody'), 'the account is not said');
  };
  const other = join(dir, 'another');
  await writeFile(other, account);
  for (const mode of [0o644, 0o640, 0o604, 0o620, 0o602]) {
    await chmod(other, mode);
    await refused(other, /^account-file: others may read or change it/);
  }
  await chmod(other, 0o600);
  for (const text of ['', '\n', `${account} ${account}`, `${account}\n${account}\n`]) {
    await writeFile(other, text);
    await refused(other, /^account-file: it must hold one account id/);
  }
  await refused(dir, /^account-file: it is no file/);
  // The id itself where the file belongs: not a word of it is said.
  for (const given of [join(dir, 'none'), account]) await refused(given, /^account-file: what --account names cannot be opened \(ENOENT\); give a file that holds the id$/);
});
