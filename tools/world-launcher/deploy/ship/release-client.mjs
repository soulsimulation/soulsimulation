#!/usr/bin/env node
// The release's feed item (#1969). It needs this file, release-item.mjs, v2/client/release.json and the tags, nothing
// else: release.yml's feed step puts the first two into the tree of a tag and runs them there.
//
//   node release-client.mjs feed --version <release> --origin <https origin> (--port <launcher port> [--base /] | --ssh <target>)
//     After the health checks. Posts one `release` item through the operator route (/__sim/op/feed-post, as op.mjs
//     feed-post): the client the worlds serve (v2/client/release.json's version and minVersion, on the `soul` line;
//     release-item.mjs, #6352) and the changelog link (<origin>/changelog#v<release>, the release's id in the feed). Idempotent: when the feed already holds a release
//     item with that link, it posts nothing. Exit 3: not posted, today's item is there already (one a UTC day). --port talks to a launcher on this machine; --ssh runs the same program on
//     the production host against its live launcher (the route is loopback only). For a release already tagged, run it
//     from a checkout of v<release> (release.yml feed_only=true).
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { PIN_FILE, releaseItem } from './release-item.mjs';

const ROOT = fileURLToPath(new URL('../../../../', import.meta.url));
const argv = process.argv.slice(2), cmd = argv[0];
const flag = (k) => { const i = argv.indexOf(`--${k}`); return i >= 0 ? argv[i + 1] : undefined; };
const git = (...a) => execFileSync('git', ['-C', ROOT, ...a], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'] }).trim();
const at = (ref, path) => { try { return execFileSync('git', ['-C', ROOT, 'show', `${ref}:${path}`], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'ignore'], maxBuffer: 64 << 20 }); } catch { return null; } };
const head = (path) => readFileSync(ROOT + path, 'utf8');
const fail = (m) => { console.error(m); process.exit(1); };

const version = flag('version');
if (cmd !== 'feed' || !/^[0-9]+(\.[0-9]+){1,2}$/.test(version ?? '')) {
  console.error('usage: release-client.mjs feed --version <release> --origin <https origin> (--port <p> [--base /] | --ssh <target>)');
  process.exit(2);
}
// the last release before this one: v<release> itself is skipped, so a feed post for an already-tagged release (release.yml
// feed_only, from a checkout of its tag) compares with the release before it, as the ship's own post did
let last; try { last = git('describe', '--tags', '--abbrev=0', '--match', 'v*', '--exclude', `v${version}`, 'HEAD'); } catch { fail('no v* tag reachable from HEAD: no last release to compare with'); }

const origin = flag('origin');
if (!/^https:\/\/[^/\s]+$/.test(origin ?? '') || !(flag('port') || flag('ssh'))) fail('feed: --origin https://<host> and --port or --ssh');
// #6352: the client the worlds serve after this release (the pin), not the release's number
const pinAt = (text) => { try { return JSON.parse(text); } catch { return null; } };
let item; try { item = releaseItem({ version, origin, pin: pinAt(head(PIN_FILE)), lastPin: pinAt(at(last, PIN_FILE)) }); } catch (e) { fail(`feed: ${e.message}`); }
// One program, run by node from stdin here (--port) or on the host (--ssh): read the whole feed on loopback; post only
// when no release item carries this link. argv: <port> <base>.
const program = `const [port, base] = process.argv.slice(2), root = 'http://127.0.0.1:' + port + base.replace(/\\/$/, ''), item = ${JSON.stringify(item)};
const say = (d) => console.log(JSON.stringify(d, null, 2));
for (let after = '';;) {
  const r = await fetch(root + '/v1/feed?limit=100' + (after ? '&after=' + after : '')); if (!r.ok) { say({ status: r.status, read: 'feed' }); process.exit(1); }
  const d = await r.json(), hit = d.items.find((i) => i.kind === 'release' && i.url === item.url);
  if (hit) { say({ status: 200, alreadyPosted: true, item: hit }); process.exit(0); }
  if (!d.items.length || d.next === after) break; after = d.next;
}
const r = await fetch(root + '/__sim/op/feed-post', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(item) });
const d = await r.json().catch(() => ({})); say({ status: r.status, ...d }); process.exit(r.ok ? 0 : d.code === 'one-a-day' ? 3 : 1);`;
// On the host: the live launcher's port, as the runbook reads it; base /.
const [bin, args] = flag('port') ? [process.execPath, ['--input-type=module', '-', flag('port'), flag('base') ?? '']]
  : ['ssh', ['-o', 'BatchMode=yes', '-o', 'ConnectTimeout=20', flag('ssh'), `P=$(sed -n 's/.*--port \\([0-9]*\\).*/\\1/p' /etc/sim-worlds/production.conf) && node --input-type=module - "$P" /`]];
try { process.stdout.write(execFileSync(bin, args, { encoding: 'utf8', input: program })); } catch (e) { 
  process.stdout.write(e.stdout ?? '');
  if (e.status !== 3) fail('feed: the release item was not posted');
  console.error('feed: not posted: the feed has its item for today, and takes one a day (UTC). Run it again tomorrow'); process.exit(3);
}
