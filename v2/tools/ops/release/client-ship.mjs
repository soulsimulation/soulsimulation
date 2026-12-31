#!/usr/bin/env node
// A client update without a release (K43 #6099; docs/release.md, "The served client without a release"): the client the pin
// on main names (v2/client/release.json) takes its place in the folder the worlds on the machine answer their client
// addresses from, and no world, gateway or page restarts. The switch itself is v2/client/served/switch.mjs with --live,
// run on the machine; this program, on client-ship.yml's runner, decides whether it may run and sends it there.
//
//   node v2/tools/ops/release/client-ship.mjs [--back] [--apply]
//     VERSION  the client, x.y.z; SHIP_TARGET  the machine (ssh), with SHIP_HIDE  more words no log may show;
//     SIM_ORIGIN  the site its worlds answer under; GITHUB_REPOSITORY; GH_TOKEN
//
//   forward   VERSION is the pin's version, and above the one served.
//   --back    one step: VERSION is the client the last switch replaced, under the same Souls release, and the pin lists
//             it by the same hash; the pin's own is the one served. A home that took the later client keeps it.
//   --apply   without it, a dry run: every check, on the machine too, and nothing changed there.
//
// It stops, with nothing changed, when: VERSION is not that client; a release, an install or a rollback runs or waits
// (asked twice, the second time right before the machine is asked), or holds release.lock there; the release the worlds
// run has no tag yet; the client's kit is not in that release (a client may count only on what the worlds have, and the
// page loads its library from this folder); the file, or, under the lock, the folder's release, client, protocol or
// oldest accepted client is not the one expected (switch.mjs). The oldest accepted client moves only with a Souls release.
// One thing it mends first: a run the machine broke off between the switch's two renames leaves no served folder and the
// one before as `client.previous`; --apply puts that back (`putBack`), then goes on.
//
// The chat-app connector (souls-mcp.service) has a copy of its own, which only a release replaces: the last line of
// every run says so. The log is public: no host, user, address or folder of the machine is in any line (`hiding`).

import { spawnSync } from 'node:child_process';
import { copyFileSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { isMain } from '../../../../tools/lib/is-main.mjs';
import { checkProtocol, fetchRelease, readPin, readReleaseJson, SITE_CONFIG } from '../../../client/pin.mjs';
import { SERVED_PIN, SwitchRefused } from '../../../client/served/switch.mjs';

const ROOT = resolve(dirname(fileURLToPath(import.meta.url)), '../../../..');
const X_Y_Z = /^\d+\.\d+\.\d+$/, RELEASE = /^\d+\.\d+(\.\d+)?$/, PATH = /^\/[A-Za-z0-9/_.-]+$/, ORIGIN = /^https?:\/\/[A-Za-z0-9.-]+(:\d+)?$/;
const refuse = (code, message) => { throw new SwitchRefused(code, message); };
const above = (a, b) => { const [x, y] = [a, b].map((v) => v.split('.').map(Number)), i = x.findIndex((n, k) => n !== y[k]); return i >= 0 && x[i] > y[i]; };
/** The workflows that change the machine's programs, worlds or served client. */
export const AT_WORK = ['release.yml', 'release-v2.yml', 'install-v2.yml', 'rollback-v2.yml', 'rollback.yml'];
export const CONNECTOR = 'Chat-app users keep the old client: the chat-app connector has a copy of its own, which only a Souls release replaces.';

/** A line for a public log: none of `words`, no address, no user@host and no folder of a machine. */
export const hiding = (words = []) => (line) => words.filter(Boolean).sort((a, b) => b.length - a.length)
  .reduce((s, w) => s.replace(new RegExp(`(?<![\\w-])${w.replace(/[^\w-]/g, '\\$&')}(?![\\w-])`, 'g'), '<hidden>'), String(line))
  .replace(/[\w.+-]+@[\w.-]+/g, '<hidden>')
  .replace(/\b(\d{1,3}\.){3}\d{1,3}\b/g, '<address>').replace(/\[?\b[0-9a-f]{0,4}(:[0-9a-f]{0,4}){3,}\]?/gi, '<address>')
  .replace(/(^|[^\w/.<>])\/(?!\/)(?:[^\s/'"`]+\/)+/g, '$1');

/** A site's host, which the log hides too: a message of the switch names the address it asked. */
export const hostOf = (site) => { try { return new URL(site).host; } catch { return ''; } };

/**
 * What to serve: the pin itself, or, one step `back`, the pin's window around the release `version` it lists: that
 * release by the hash the pin gives it, its kit from its own release.json, and the pin's own release still accepted.
 */
export function chosen({ pin, version, back = false, read = readReleaseJson }) {
  if (!X_Y_Z.test(version ?? '')) refuse('ship.usage', 'the version is x.y.z');
  if (!back) return version === pin.version ? pin : refuse('ship.not-the-pin', `the pin on main names client ${pin.version}, not ${version}: nothing changed`);
  const before = pin.supported.find((r) => r.version === version);
  if (!before) refuse('ship.not-in-the-pin', `the pin on main does not list client ${version} among those before ${pin.version}: nothing changed`);
  const own = read(version);
  if (own?.version !== version || own.sha256 !== before.sha256) refuse('ship.not-in-the-pin', `client ${version}'s own release.json names another file than the pin does: nothing changed`);
  const { version: v, sha256, bytes } = pin;
  return { ...pin, ...before, kit: { version: own.kit?.version, protocol: own.kit?.protocol }, supported: [{ version: v, sha256, bytes }, ...pin.supported.filter((r) => r !== before)] };
}

/** Whether `to` may take the place of the client served now: only up, or with `back` only from the pin's own. */
export function checkStep({ now, to, pin, back = false }) {
  if (back && now !== pin.version) refuse('ship.nothing-to-go-back-from', `the site serves client ${now}, not the pin's ${pin.version}: nothing changed`);
  if (!back && above(now, to.version)) refuse('ship.lower', `the site serves client ${now}, above ${to.version}; a lower one goes only as one step back: nothing changed`);
}

/** The runs of AT_WORK that have not ended, as `<workflow> <status>`; refused when GitHub does not say. */
export function atWork({ repository, run = spawnSync }) {
  return AT_WORK.flatMap((workflow) => {
    const g = run('gh', ['run', 'list', '-R', repository, '--workflow', workflow, '--limit', '100', '--json', 'status'], { encoding: 'utf8', timeout: 60_000 });
    let runs;
    try { runs = g.status === 0 ? JSON.parse(g.stdout) : null; } catch { runs = null; }
    if (!Array.isArray(runs)) refuse('ship.unknown', `GitHub does not say whether ${workflow} is at work: nothing changed`);
    return runs.filter((r) => r.status !== 'completed').map((r) => `${workflow} ${r.status}`);
  });
}
const free = async (ask) => {
  const busy = await ask();
  if (busy.length) refuse('ship.release-at-work', `a release, install or rollback is at work (${busy.join(', ')}): nothing changed; run this again when it has ended`);
};

/** The client and the Souls release the site's worlds name. */
export async function liveAt(origin, { get = fetch } = {}) {
  let c;
  try {
    const r = await get(`${origin}${SITE_CONFIG}`, { signal: AbortSignal.timeout(30_000) });
    c = r.ok ? await r.json() : null;
  } catch { c = null; }
  const live = { version: c?.soulClient?.version, release: c?.world?.release };
  if (!X_Y_Z.test(live.version ?? '') || !RELEASE.test(live.release ?? '')) refuse('ship.live-unknown', 'the site does not name the client and the Souls release it serves: nothing changed');
  return live;
}

/** Refused unless the kit's tag is in the live release's: a client may count only on what the worlds run. */
export function checkKit(kit, release, { run = spawnSync, root = ROOT } = {}) {
  const git = (...a) => run('git', ['-C', root, ...a], { encoding: 'utf8' }).status;
  const tag = (t) => git('rev-parse', '--verify', '--quiet', `refs/tags/${t}^{commit}`) === 0;
  if (!tag(`v${release}`)) refuse('ship.no-tag', `Souls release ${release} is served and has no tag v${release}, so it is not finished: nothing changed`);
  if (!/^\d+\.\d+$/.test(kit ?? '') || !tag(`kit-${kit}`)) refuse('ship.no-tag', `the client's kit ${kit} has no tag: nothing changed`);
  if (git('merge-base', '--is-ancestor', `kit-${kit}`, `v${release}`) !== 0) {
    refuse('ship.kit-ahead', `the client's kit ${kit} is newer than Souls release ${release}, which the worlds run: this client goes out with the next release, nothing changed`);
  }
}

/**
 * The machine's part, for a shell there: the archive on stdin unpacked in a temporary folder, and its switch.mjs run.
 * An apply takes release.lock, whole and without waiting, before the first look at the served folder and holds it until
 * the check after the switch is over, as release.sh's `alone` holds it through a move. A dry run changes nothing: it
 * only asks whether the lock is free, so it never makes a release refuse. Then the connector's release (version.env).
 */
export function onMachine({ release, was, back = false, origin, apply = false, lib = '/usr/local/lib/souls', worlds = '/var/lib/souls/worlds' }) {
  if (![lib, worlds].every((p) => PATH.test(p)) || !RELEASE.test(release) || !X_Y_Z.test(was) || !ORIGIN.test(origin)) refuse('ship.usage', 'a value for the machine is not of its form: nothing changed');
  const args = [`--served ${lib}/client`, '--pin "$d/pin.json"', '--from "$d/client.tar"', `--check ${origin}${SITE_CONFIG.replace(/\/v1\/config$/, '')}`,
    `--live ${release} --was ${was}`, ...(back ? ['--back'] : []), ...(apply ? [] : ['--dry-run'])].join(' ');
  const say = (code, message) => `echo '${JSON.stringify({ ok: false, code, message })}'`;
  return `set -u; umask 022; d=$(mktemp -d) || exit 1; trap 'rm -rf "$d"' EXIT
tar -xzf - -C "$d" || exit 1
command -v flock > /dev/null && [ -w ${worlds} ] || { ${say('ship.no-lock', 'the lock that keeps a release away cannot be taken: nothing changed')}; exit 1; }
${apply ? `flock -x -n -E 75 ${worlds}/release.lock` : `flock -s -n -E 75 ${worlds}/release.lock true &&`} node "$d/switch.mjs" ${args}; s=$?
[ $s != 75 ] || ${say('ship.release-at-work', 'a release, or work on a world, holds the lock on the machine: nothing changed; run this again when it has ended')}
echo "connector=$(sed -n 's/^MCP_VERSION=\\([0-9.]*\\)$/\\1/p' ${lib}/mcp/version.env 2> /dev/null)"
exit $s
`;
}

/**
 * For the machine, when the site names no client: the served folder is gone and the one before is kept, so a switch was
 * broken off between its two renames. --apply puts it back, under release.lock; without it that is only said. With a
 * release's own `.client.old` beside it, it was that release's move that broke off: then it is left alone, since the
 * one kept may be of an earlier release.
 */
export function putBack({ apply = false, lib = '/usr/local/lib/souls', worlds = '/var/lib/souls/worlds' }) {
  if (![lib, worlds].every((p) => PATH.test(p))) refuse('ship.usage', 'a value for the machine is not of its form: nothing changed');
  const c = `${lib}/client`, moved = `${lib}/.client.old`;
  return `if [ -e ${c} ] || [ -e ${moved} ] || [ ! -f ${c}.previous/${SERVED_PIN} ]; then echo '{"ok":true,"broken":false}'; exit 0; fi
${apply ? `flock -x -n -E 75 ${worlds}/release.lock sh -c '[ -e ${c} ] || { [ ! -e ${moved} ] && mv ${c}.previous ${c}; }' || { echo '${JSON.stringify({ ok: false, code: 'ship.release-at-work', message: 'the served folder is gone and could not be put back, most likely because the lock on the machine is held: run this again when no release is at work' })}'; exit 1; }
` : ''}echo '{"ok":true,"broken":true}'
`;
}

/** Runs `script` on the machine, `input` on its stdin; gives its answer, the last JSON line with `ok`. */
function onIt({ target, script, input, ssh = ['ssh', '-o', 'BatchMode=yes', '-o', 'ConnectTimeout=20'] }) {
  const [bin, ...args] = ssh, r = spawnSync(bin, [...args, target, script], { input, encoding: 'utf8', timeout: 300_000, maxBuffer: 16 << 20 });
  let out;
  for (const l of (r.stdout ?? '').split('\n')) try { const j = JSON.parse(l); if (typeof j?.ok === 'boolean') out = j; } catch { /* not its answer */ }
  // No answer is not a refusal: the switch may have been made. ssh's own words name the machine, so they are not said.
  if (!out || out.ok !== (r.status === 0)) refuse('ship.no-answer', `the machine gave no clear answer (exit ${r.status ?? 'none'}): look at what the site serves before anything else`);
  return { ...out, connector: /^connector=([0-9.]+)$/m.exec(r.stdout)?.[1] };
}

/** Sends the file, its pin and switch.mjs to the machine and runs `script` there; gives switch.mjs's answer. */
export function send({ target, file, pin, script, ssh }) {
  const d = mkdtempSync(join(tmpdir(), 'client-ship-'));
  try {
    copyFileSync(file, join(d, 'client.tar'));
    copyFileSync(join(ROOT, 'v2/client/served/switch.mjs'), join(d, 'switch.mjs'));
    writeFileSync(join(d, 'pin.json'), JSON.stringify(pin));
    const t = spawnSync('tar', ['-czf', '-', 'client.tar', 'switch.mjs', 'pin.json'], { cwd: d, maxBuffer: 256 << 20, env: { ...process.env, COPYFILE_DISABLE: '1' } });
    if (t.status !== 0) refuse('ship.failed', 'the client could not be packed: nothing changed');
    return onIt({ target, script, input: t.stdout, ssh });
  } finally { rmSync(d, { recursive: true, force: true }); }
}

/** The whole run; gives the machine's answer. What it asks of GitHub, git and the site can be answered by a test. */
export async function ship({ version, back = false, apply = false, origin, target, repository, pin = readPin(), ask = () => atWork({ repository }), live = () => liveAt(origin),
  kit = checkKit, fetchFile = fetchRelease, read, ssh, lib, worlds, say = console.log }) {
  if (!ORIGIN.test(origin ?? '') || !target || !repository) refuse('ship.usage', 'SIM_ORIGIN, SHIP_TARGET and GITHUB_REPOSITORY are needed');
  const to = chosen({ pin, version, back, read });
  await free(ask);
  let now;
  try { now = await live(); } catch (e) {
    if (e.code !== 'ship.live-unknown') throw e;
    const found = onIt({ target, script: putBack({ apply, lib, worlds }), ssh });
    if (!found.ok) refuse(found.code, found.message);
    if (!found.broken) throw e;
    if (!apply) refuse('ship.broken-off', 'the served folder is gone and the client before is kept: a run was broken off between its two steps. A real run puts it back first, then goes on. Nothing changed');
    say('The served folder was gone: a run was broken off between its two steps. The client before is back in place.');
    now = await live();
  }
  say(`Served now: client ${now.version}, by worlds of Souls release ${now.release}. Asked for: client ${version}${back ? ', one step back' : ''}.`);
  checkStep({ now: now.version, to, pin, back });
  checkProtocol(to);
  await kit(to.kit.version, now.release);
  const file = await fetchFile(to);
  say(`The file is the pin's: ${to.bytes} bytes, sha256 ${to.sha256}. Its kit ${to.kit.version} is in Souls release ${now.release}.`);
  const script = onMachine({ release: now.release, was: now.version, back, origin, apply, lib, worlds });
  await free(ask);
  const out = send({ target, file, pin: to, script, ssh });
  if (!out.ok) refuse(out.code, out.message);
  say(out.unchanged ? `Client ${out.version} is served already: nothing changed.`
    : out.dry ? `Dry run: every check passed. A real run would serve client ${out.version} in place of ${out.from?.version}. Nothing changed.`
      : `Client ${out.version} is served in place of ${out.from?.version}, and a world names it. No world was restarted.`);
  if (back && !out.dry) say(`A home that already took client ${pin.version} keeps it: for it only a newer client helps. The pin on main still names ${pin.version}, so the next Souls release serves it again unless the pin changes first.`);
  if (out.connector) say(`The chat-app connector is the one of Souls release ${out.connector}.`);
  return out;
}

if (isMain(import.meta.url)) {
  const { VERSION: version, SHIP_TARGET: target, SHIP_HIDE = '', SIM_ORIGIN: origin, GITHUB_REPOSITORY: repository } = process.env, args = process.argv.slice(2);
  const plain = hiding([target, hostOf(origin), ...SHIP_HIDE.split(/\s+/)]), say = (l) => console.log(plain(l));
  try {
    const odd = args.find((a) => !['--back', '--apply'].includes(a));
    if (odd !== undefined) refuse('ship.usage', 'client-ship.mjs [--back] [--apply]');
    await ship({ version, back: args.includes('--back'), apply: args.includes('--apply'), origin, target, repository, say });
  } catch (e) {
    say(`Stopped: ${e.code ?? 'ship.failed'}: ${e.message}`);
    process.exitCode = 1;
  }
  console.log(CONNECTOR);
}
