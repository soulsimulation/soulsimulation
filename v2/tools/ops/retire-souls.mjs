#!/usr/bin/env node
// Retires a list of one account's Souls, on the directory's own machine (#10952; docs/runbook/retire-souls.md):
//
//   node retire-souls.mjs --account <file> <soul> [<soul> ...] --directory <direct loopback origin>
//   node retire-souls.mjs --account <file> <soul> [<soul> ...] --directory <direct loopback origin> --yes --record <new file>
//   node retire-souls.mjs --account <file> <soul> [<soul> ...] --directory <direct loopback origin> --check
//
// Without --yes it shows the list and changes nothing. The directory alone judges it (`/v1/pair/operator/retire-list`,
// v2/crates/directoryd/src/pairing/souls/retire_list.rs): one Soul that may not go refuses the whole list. With --yes
// the list is shown first all the same, then written to the record, then retired: a run that breaks off has said what
// it was about to do. A Soul is retired once the directory has it so; its world takes the body and the keys out when its
// files are written on its machine, and a world where that is not known to be so is named, with exit status 1. --check
// asks again for Souls that are retired. The account's id is read from a file that only its owner may read, so it is on no
// command line; neither what it prints nor the record names it. It reads no credential and no store.
import { open, realpath } from 'node:fs/promises';
import { basename, dirname, isAbsolute, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';
import { isMain } from '../../../tools/lib/is-main.mjs';

const USAGE = 'Use retire-souls.mjs --account <file> <soul> [<soul> ...] --directory <direct loopback origin> [--yes --record <new file> | --check]';
/** The directory's own limit (LIST_MOST). */
const MOST = 50;
const WHY = {
  'not-yours': 'is another account\'s',
  'unknown-soul': 'is not known here, or was never paired, so nobody can say whose it is',
  'soul-retired': 'is retired already',
  creator: 'has the id a person makes worlds with, which is no Soul\'s',
  'not-a-soul': 'is no Soul\'s id (soul-<32 hex>-<number>)',
  'not-retired': 'is not retired, so there is nothing to check',
  'named-twice': 'is in the list twice',
  'world-unknown': 'has no world noted, so nobody would take its body out',
  'world-unplaced': 'is in a world that is not placed here, or the directory has no map of its worlds, so nobody would take its body out',
  'world-unclear': 'has a key for another world than the one noted, so nobody can say which holds its body',
};

function options(args) {
  const souls = [], given = { yes: false, check: false };
  for (let i = 0; i < args.length; i++) {
    if (args[i] === '--yes' || args[i] === '--check') given[args[i].slice(2)] = true;
    else if (args[i] === '--directory' || args[i] === '--record' || args[i] === '--account') {
      const value = args[++i];
      if (!value || value.startsWith('--')) throw new Error(USAGE);
      given[args[i - 1].slice(2)] = value;
    } else if (args[i].startsWith('-')) throw new Error(USAGE);
    else souls.push(args[i]);
  }
  if (!souls.length || !given.account || !given.directory || given.yes !== Boolean(given.record) || (given.yes && given.check)) throw new Error(USAGE);
  if (souls.length > MOST) throw new Error(`list-size: ${souls.length} Souls, and one list takes at most ${MOST}; make two`);
  const origin = new URL(given.directory), host = origin.hostname.replace(/^\[|\]$/g, '');
  if (origin.protocol !== 'http:' || origin.username || origin.password || origin.search || origin.hash
      || origin.pathname !== '/' || !(host === 'localhost' || host === '::1' || /^127(?:\.\d{1,3}){3}$/.test(host))) {
    throw new Error('operator.direct-only');
  }
  return { ...given, origin, souls };
}

/** The account's id, alone in `file`: refused when anybody but the file's owner may use it, and never said. Nor is what
 *  was given for a file: it may be the id itself. */
async function accountIn(file) {
  const handle = await open(file, 'r').catch((e) => { throw new Error(`account-file: what --account names cannot be opened (${e.code}); give a file that holds the id`); });
  try {
    const is = await handle.stat();
    if (!is.isFile()) throw new Error('account-file: it is no file');
    if (is.mode & 0o077) throw new Error('account-file: others may read or change it; chmod 600 it first');
    const account = (await handle.readFile('utf8')).trim();
    if (!/^\S+$/.test(account)) throw new Error('account-file: it must hold one account id and nothing else');
    return account;
  } finally {
    await handle.close();
  }
}

const line = (s) => ['  ', s.name ?? '(no name)', s.world ?? '(no world)',
  s.paired ? `last paired ${new Date(s.paired * 1000).toISOString().slice(0, 16).replace('T', ' ')} UTC` : 'not paired',
  s.connected ? 'an agent is connected' : 'no agent',
  ...(s.uncollected ? [`${s.uncollected} approved pairing${s.uncollected === 1 ? '' : 's'} with a key nobody has collected`] : []), s.soul,
  ...(s.refused ? [`REFUSED ${s.refused}: ${WHY[s.refused] ?? 'may not go'}`] : [])].join('  ');

/** The record's real place, refused inside this repository so that nobody's Souls are ever committed. */
async function outside(file) {
  const repo = await realpath(fileURLToPath(new URL('../../../', import.meta.url)));
  const at = join(await realpath(dirname(resolve(file))), basename(file));
  const rel = relative(repo, at);
  if (!rel.startsWith('..') && !isAbsolute(rel)) throw new Error('operator.record-in-repo');
  return at;
}

/** What the command says, and whether it did what it was asked. */
export async function run(args, request = fetch, now = () => new Date().toISOString()) {
  const { origin, account: holds, souls, yes, check, record } = options(args), account = await accountIn(holds);
  const ask = async (what) => {
    const response = await request(new URL('/v1/pair/operator/retire-list', origin), {
      method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify({ account, souls, ...what }),
      redirect: 'error', signal: AbortSignal.timeout(180_000),
    });
    const said = await response.json();
    if (response.ok ? said.ok !== true : said.refused !== 'list-refused') {
      throw new Error(said.refused ?? `directory.status-${response.status}`);
    }
    return said;
  };
  const rows = (said) => said.souls.map(line).join('\n');
  const refused = (said) => ({ ok: false, text: `REFUSED, the whole list. Nothing was changed: ${said.souls.filter((s) => s.refused).length} of ${said.souls.length} may not go.\n${rows(said)}` });
  // Anything but a plain yes, and a list of worlds with it, is no yes: nothing is called retired on it.
  const sure = (said) => {
    if (said.retired !== true || !Array.isArray(said.pending)) throw new Error('the directory did not say that they are retired');
    return said;
  };
  /** Whether every world took them, and in words which did not. */
  const taken = ({ pending }) => (pending.length === 0
    ? { ok: true, text: 'Every world\'s files are written: it takes the bodies out within seconds. Look at each world.' }
    : { ok: false, text: `${pending.map((w) => `PENDING: retired in the directory, not yet taken by world ${w}.`).join('\n')}\n`
      + 'Until then the bodies may stand there and their keys may still open. The directory tries again by itself while the\n'
      + 'world is placed here. Ask again: the same command with --check alone.' });

  const file = yes ? await outside(record) : null;
  if (check) {
    const said = await ask({ check: true });
    if (said.refused) return { ok: false, text: `Not all of these are this account's retired Souls. Nothing was changed.\n${rows(said)}` };
    const now = taken(sure(said));
    return { ok: now.ok, text: `${said.souls.length} Souls are retired:\n${rows(said)}\n${now.text}` };
  }
  const shown = await ask({ confirm: false });
  if (shown.refused) return refused(shown);
  if (!yes) {
    return { ok: true, text: `${shown.souls.length} Souls of this account would be retired, for good:\n${rows(shown)}\n`
      + 'What would happen: each one\'s key ends, its running world takes its body out and puts down what it holds. What it\n'
      + 'made stays, and so do recordings. An approved pairing whose key nobody has collected is cancelled. No command\n'
      + 'brings a Soul back.\n'
      + 'Nothing was changed. To do it: the same command with --yes --record <new file>.' };
  }
  const handle = await open(file, 'wx', 0o600);
  const note = async (what) => { await handle.write(`${JSON.stringify({ at: now(), ...what })}\n`); await handle.sync(); };
  try {
    await note({ about_to_retire: shown.souls });
    let said;
    try {
      said = await ask({ confirm: true });
      if (!said.refused) sure(said);
    } catch (e) {
      await note({ failed: e.message, retired: 'not known' });
      throw new Error(`${e.message}: it is not known whether they are retired. Show the list again, without --yes; if each is soul-retired, ask with --check`);
    }
    await note(said.refused ? { refused: said.souls } : { retired: said.souls.map((s) => s.soul), pending: said.pending });
    if (said.refused) return refused(said);
    const done = taken(said);
    return { ok: done.ok, text: `Retired ${said.souls.length} Souls in the directory, for good:\n${rows(said)}\n${done.text}\nWritten to the record.` };
  } finally {
    await handle.close();
  }
}

if (isMain(import.meta.url)) {
  run(process.argv.slice(2)).then(({ ok, text }) => { console.log(text); process.exitCode = ok ? 0 : 1; }).catch((e) => {
    console.error(`retire-souls: ${e.message}`);
    process.exitCode = 1;
  });
}
