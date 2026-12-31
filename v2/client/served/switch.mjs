#!/usr/bin/env node
// A machine starts serving a client release chosen by version and hash, with no restart and no Souls release (K43
// #6099; docs/release.md, "The served client without a release"). Every world on a machine answers its client addresses from
// one folder (/usr/local/lib/souls/client), read on each request (serve.mjs), so replacing that folder is the switch:
//
//   1. The pin names the release by version and by the SHA-256 of its file (`soul-client-<x.y.z>.tar`, the served set).
//      A file whose bytes hash to anything else, or that runs past the pin's length, is refused before anything is
//      touched.
//   2. The file is unpacked beside the folder, staged by its hash, and checked: soul-client.json gives the pin's
//      version, the release holds only regular files it lists, and each has the bytes and hash it states.
//   3. The folder becomes `<folder>.previous` (the one kept before is dropped) and the staged copy takes its place. A
//      run after a stop between those two renames finds no folder and keeps `.previous` as it is: the one copy left.
//   4. With --check, a world's /v1/config must give the new version and client hash within 15 s; otherwise the
//      earlier folder is put back. Worlds, gateways, the page and the directory are not touched.
//
// A rollback is the earlier pin, switched again. A release already served is left as it is. Run one at a time on a
// machine (the workflow's concurrency group).
//
// With --live, the folder is one a Souls release put there, and stays one: the staged copy gets what a release writes
// beside the client (`dress`: the oldest client the world accepts, and the pin's copy the gateways read it from), and
// the world it names, its release and protocol, is the one the folder names now. Refused, with nothing changed: a
// folder that names no world, another release than --live, another client than --was, the pin's version there from
// another file, a kit of another protocol, and a pin whose oldest accepted client is not the folder's (that moves with a
// release). --back: only to the client in `<folder>.previous`, kept by a switch under the same Souls release.
// --dry-run checks all of it in a temporary folder and changes nothing.
//
//   node v2/client/served/switch.mjs --served <folder> --pin <release.json> --from <file | http(s) address> [--check <world address>]
//                                    [--live <Souls release> --was <x.y.z> [--back]] [--dry-run]
//     prints one JSON line, {ok: true, version, sha256, clientSha256, from, kept} or {ok: false, code, message}; a
//     refusal exits 1.

import { spawnSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { chmodSync, existsSync, lstatSync, mkdirSync, mkdtempSync, readdirSync, readFileSync, realpathSync, renameSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { basename, dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const X_Y_Z = /^\d+\.\d+\.\d+$/, HEX = /^[0-9a-f]{64}$/, NAME = /^[a-z0-9_][a-z0-9_.-]*$/i;
/** The longest release file taken when the pin gives no length; a served set is a few MB. */
export const MAX_BYTES = 64 * 1024 * 1024;
export const FETCH_MS = 120_000, CHECK_MS = 15_000;
const sha = (b) => createHash('sha256').update(b).digest('hex');
const readJson = (file) => { try { return JSON.parse(readFileSync(file, 'utf8')); } catch { return null; } };

export class SwitchRefused extends Error {
  constructor(code, message) { super(message); this.code = code; }
}
const refuse = (code, message) => { throw new SwitchRefused(code, message); };

/** The served set's copy of the pin: the pin, and the world serving it (`release`, the Souls release, or null). */
export const SERVED_PIN = 'release.json';
export const servedPin = (pin, { release = null, protocol }) => ({ ...pin, world: { release, protocol, kit: pin.kit.version } });

/** What the world writes into an unpacked release in `dir`: the pin's minVersion in its soul-client.json, and SERVED_PIN. */
export function dress(dir, pin, world) {
  const manifest = join(dir, 'soul-client.json'), c = JSON.parse(readFileSync(manifest, 'utf8'));
  if (c.minVersion !== pin.minVersion) writeFileSync(manifest, JSON.stringify({ ...c, minVersion: pin.minVersion }, null, 2) + '\n');
  writeFileSync(join(dir, SERVED_PIN), JSON.stringify(servedPin(pin, world), null, 2) + '\n');
  return { ...c, minVersion: pin.minVersion };
}

/** The world the live folder `dir` names, once `pin` may take its place there (--live, --was, --back); else refused. */
function worldOf(dir, pin, { release, was, back }, previous) {
  const p = readJson(join(dir, SERVED_PIN)), c = readJson(join(dir, 'soul-client.json')), w = p?.world;
  if (!c || typeof w?.release !== 'string' || !Number.isInteger(w.protocol) || !X_Y_Z.test(p.minVersion ?? '')) {
    refuse('switch.live-unknown', `the served folder names no Souls release, protocol and oldest client (${SERVED_PIN}); nothing changed`);
  }
  if (w.release !== release) refuse('switch.live-moved', `the served folder is of Souls release ${w.release}, not ${release}; nothing changed`);
  if (c.version !== was) refuse('switch.live-moved', `the served client is ${c.version}, not ${was}; nothing changed`);
  if (c.version === pin.version && p.sha256 !== pin.sha256) refuse('switch.other-file', `client ${c.version} is served from another file than the pin's; nothing changed`);
  if (pin.kit?.protocol !== w.protocol) refuse('switch.protocol', `the client speaks protocol ${pin.kit?.protocol}, the world ${w.protocol}; nothing changed`);
  if (pin.minVersion !== p.minVersion) refuse('switch.floor', `the pin's oldest accepted client is ${pin.minVersion}, the world's ${p.minVersion}: that moves with a Souls release; nothing changed`);
  if (back) {
    // A Souls release puts its own folder there and keeps none, so what is kept is the client before only under the same one.
    const kept = readJson(join(previous, SERVED_PIN));
    if (dir === previous || kept?.version !== pin.version || kept.sha256 !== pin.sha256 || kept.world?.release !== w.release) {
      refuse('switch.not-the-one-before', `client ${pin.version} is not the one a switch under Souls release ${w.release} replaced; nothing changed`);
    }
  }
  return { release: w.release, protocol: w.protocol };
}

/** The release file's bytes, from a path or an http(s) address; refused once past `limit` bytes. */
async function bytesOf(from, get, limit, within) {
  const tooLarge = () => refuse('switch.too-large', `${from} runs past ${limit} bytes; nothing changed`);
  if (!/^https?:\/\//.test(from)) {
    let size;
    try { size = statSync(from).size; } catch (e) { refuse('switch.unreachable', `${from}: ${e.code ?? e.message}`); }
    if (size > limit) tooLarge();
    return readFileSync(from);
  }
  let r;
  try { r = await get(from, { signal: AbortSignal.timeout(within) }); } catch (e) { refuse('switch.unreachable', `${from}: ${e.message}`); }
  if (!r.ok) refuse('switch.unreachable', `${from} answered ${r.status}`);
  const parts = [];
  let n = 0;
  try {
    for await (const part of r.body ?? []) {
      n += part.length;
      if (n > limit) tooLarge();
      parts.push(part);
    }
  } catch (e) {
    if (e instanceof SwitchRefused) throw e;
    refuse('switch.unreachable', `${from}: ${e.message}`);
  }
  return Buffer.concat(parts);
}

/** soul-client.json of an unpacked release, once it names `version`, the release holds only the regular files it
 * lists, and each matches. */
function checked(dir, version) {
  const manifest = join(dir, 'soul-client.json');
  const c = existsSync(manifest) && lstatSync(manifest).isFile() ? readJson(manifest) : null;
  if (!c || !Array.isArray(c.files)) refuse('switch.not-a-release', 'the release holds no soul-client.json with its files');
  if (c.version !== version) refuse('switch.version-mismatch', `the release is ${c.version}; the pin names ${version}`);
  if (c.files.find((f) => f.name === 'eden.mjs')?.sha256 !== c.sha256) refuse('switch.file-mismatch', 'soul-client.json gives the client one hash and eden.mjs another');
  const listed = new Set(c.files.map((f) => f.name));
  for (const e of readdirSync(dir, { withFileTypes: true, recursive: true })) {
    const rel = join(relative(dir, e.parentPath), e.name);
    if (!e.isFile() || (rel !== 'soul-client.json' && !listed.has(rel))) refuse('switch.not-a-release', `the release holds ${rel}, not a file soul-client.json lists`);
  }
  for (const f of c.files) {
    if (!NAME.test(f.name ?? '')) refuse('switch.not-a-release', `soul-client.json lists ${JSON.stringify(f.name)}`);
    const p = join(dir, f.name);
    if (!existsSync(p) || !lstatSync(p).isFile()) refuse('switch.file-mismatch', `${f.name} is listed but not a file in the release`);
    const b = readFileSync(p);
    if (b.length !== f.bytes || sha(b) !== f.sha256) refuse('switch.file-mismatch', `${f.name} is not the file soul-client.json describes`);
  }
  return c;
}

/** The world's /v1/config, or null (no answer within `within` included). */
async function servedAt(world, get, within) {
  try {
    const r = await get(`${world.replace(/\/+$/, '')}/v1/config`, { redirect: 'manual', signal: AbortSignal.timeout(within) });
    return r.ok ? await r.json() : null;
  } catch { return null; }
}

/**
 * Serves the release `pin` names ({version, sha256 of the release file, bytes?}) from the folder `served`, taking the
 * file from `from`; with `check`, a world address that must then give it. Throws SwitchRefused, with the served
 * folder as it was, when the file, the release or the world's answer is not the one named. `live` ({release, was, back?}):
 * the folder a Souls release put there, dressed as one (`dress`). `dry`: every check, and nothing changed. `rename` is
 * for tests.
 */
export async function switchRelease({ served, pin, from, check, live, dry = false, get = fetch, fetchMs = FETCH_MS, checkMs = CHECK_MS, rename = renameSync }) {
  served = resolve(served);
  if (!X_Y_Z.test(pin?.version ?? '') || !HEX.test(pin?.sha256 ?? '')) refuse('switch.bad-pin', 'the pin needs {"version": "x.y.z", "sha256": "<64 hex>"}');
  const previous = `${served}.previous`, hadServed = existsSync(served), now = hadServed ? served : previous;
  const world = live && worldOf(now, pin, live, previous);
  const file = await bytesOf(from, get, pin.bytes ?? MAX_BYTES, fetchMs), hash = sha(file);
  if (hash !== pin.sha256) refuse('switch.hash-mismatch', `${basename(from)} hashes to ${hash}, not the pin's ${pin.sha256}; nothing changed, the served client is as it was`);
  if (pin.bytes !== undefined && pin.bytes !== file.length) refuse('switch.hash-mismatch', `${basename(from)} is ${file.length} bytes, not the pin's ${pin.bytes}; nothing changed`);

  // Staged by its hash beside the folder, so the last step is a rename on one disk.
  // A dry run unpacks it in a temporary folder of its own.
  const staged = dry ? mkdtempSync(join(tmpdir(), 'client-switch-')) : join(dirname(served), `.${basename(served)}.${hash}`);
  rmSync(staged, { recursive: true, force: true });   // this command's own staging of the same release, left by a stop
  mkdirSync(staged, { recursive: true });
  let c;
  try {
    // Unpacked in the folder itself, not by `-C <path>`: Git for Windows' tar cannot open a `D:\…` path it is given.
    const t = spawnSync('tar', ['-xf', '-', '--no-same-owner', '--no-same-permissions'], { input: file, cwd: staged });
    if (t.status !== 0) refuse('switch.not-a-release', `the release does not unpack: ${String(t.stderr).trim()}`);
    c = checked(staged, pin.version);
    if (live) {
      dress(staged, pin, world);
      // Read by the gateways and the origin, which are other users than the one that switches.
      chmodSync(staged, 0o755);
      for (const n of readdirSync(staged)) chmodSync(join(staged, n), 0o644);
    }
  } catch (e) { rmSync(staged, { recursive: true, force: true }); throw e; }

  const was = readJson(join(now, 'soul-client.json')), before = was ? { version: was.version, sha256: was.sha256 } : null;
  const result = { ok: true, version: c.version, sha256: hash, clientSha256: c.sha256, from: before };
  // The same client stays, and the one kept before it too, whatever else its pin says (its oldest accepted one is the same: `worldOf`).
  if (hadServed && was?.version === c.version && was?.sha256 === c.sha256) {
    rmSync(staged, { recursive: true, force: true });
    return { ...result, unchanged: true };
  }
  if (dry) {
    rmSync(staged, { recursive: true, force: true });
    return { ...result, dry: true };
  }
  // With no folder (a stop between the renames), `.previous` is the one copy left: it stays the kept one.
  if (hadServed) {
    rmSync(previous, { recursive: true, force: true });
    rename(served, previous);
  }
  const kept = existsSync(previous);
  try {
    rename(staged, served);
  } catch (e) {
    if (kept && !existsSync(served)) rename(previous, served);
    rmSync(staged, { recursive: true, force: true });
    throw e;
  }

  if (check) {
    const config = await servedAt(check, get, checkMs), seen = config?.soulClient;
    const dressed = !live || (seen?.minVersion === pin.minVersion && config?.world?.release === world.release && config?.world?.protocol === world.protocol);
    if (seen?.version !== c.version || seen?.sha256 !== c.sha256 || !dressed) {
      // Put the earlier folder back first; the new one is removed only once that is done.
      rename(served, staged);
      if (kept) {
        try { rename(previous, served); } catch (e) { rename(staged, served); throw e; }
      }
      rmSync(staged, { recursive: true, force: true });
      refuse('switch.not-served', `${check}/v1/config gives ${seen ? `${seen.version} (${String(seen.sha256).slice(0, 12)})` : 'no client'}, not ${c.version} (${c.sha256.slice(0, 12)})${dressed ? '' : ' with the oldest accepted client and the world as they were'}; the earlier client is served again`);
    }
  }
  return { ...result, kept: kept ? previous : null, ...(check ? { checked: check } : {}) };
}

// tools/lib/is-main.mjs, inlined, as in serve.mjs: this file runs where the client folder is, beside no checkout.
const startedAsScript = () => { try { return !!process.argv[1] && realpathSync(process.argv[1]) === realpathSync(fileURLToPath(import.meta.url)); } catch { return false; } };
if (startedAsScript()) {
  const args = process.argv.slice(2);
  const opt = (n) => { const k = args.indexOf(n); return k >= 0 ? args[k + 1] : undefined; };
  const [served, pinFile, from] = [opt('--served'), opt('--pin'), opt('--from')];
  let out;
  try {
    if (!served || !pinFile || !from) refuse('switch.usage', 'node switch.mjs --served <folder> --pin <release.json> --from <file | address> [--check <world address>] [--live <Souls release> --was <x.y.z> [--back]] [--dry-run]');
    const pin = readJson(pinFile) ?? refuse('switch.bad-pin', `${pinFile} is not JSON`);
    // A flag given with nothing after it is a mistake, never the plain switch.
    for (const n of ['--check', '--live', '--was']) if (args.includes(n) && !opt(n)) refuse('switch.usage', `${n} needs a value`);
    if (args.includes('--live') !== args.includes('--was') || (args.includes('--back') && !args.includes('--live'))) refuse('switch.usage', '--live and --was go together, --back with them');
    const live = args.includes('--live') ? { release: opt('--live'), was: opt('--was'), back: args.includes('--back') } : undefined;
    out = await switchRelease({ served, pin, from, check: opt('--check'), live, dry: args.includes('--dry-run') });
  } catch (e) {
    out = { ok: false, code: e.code ?? 'switch.failed', message: e.message };
  }
  console.log(JSON.stringify(out));
  process.exitCode = out.ok ? 0 : 1;
}
