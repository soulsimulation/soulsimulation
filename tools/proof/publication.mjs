#!/usr/bin/env node
// Check exact outgoing text/JSON before a GitHub write or proof upload. Never print matched values.
// node tools/proof/publication.mjs <body.md> <proof.json> ...
// Exit 0: every payload was read whole and nothing was found; one with no text in it is named as empty.
// Exit 1: something was found (its rule and line are said), or a payload could not be read as UTF-8 text and
// so was not checked. The client's `develop outgoing` holds the same rule for a contributor's computer
// (soulsimulation/soul, src/develop/private.mjs): change a shape in both.
import { isMain } from '../lib/is-main.mjs';
import { help } from '../lib/help.mjs';
import { existsSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { SCRUB_RULES, privateIPv4 } from '../../.github/scripts/guards.mjs';
import { keyShapes } from './key-shapes.mjs';

const PLACEHOLDER = /^(you|me|user|username|name|example|someone|runner|<[^>]+>|\$\{?USER\}?)$/i;
// Hosts that only make sense as placeholders or package dist-tags (`pkg@latest`), never as a device.
const NOT_A_HOST = /^(?:host|hostname|server|remote|machine|example|latest|next|beta|alpha|canary|rc|stable|lts|main|master|dev|workspace|npm|types|version)$/i;
const rules = [
  ...SCRUB_RULES,
  ['home workspace path', s => /(?:^|[\s`"'=(:])~(?![\s/\\])([A-Za-z_][\w.-]*)[/\\]/.test(s) && [...s.matchAll(/(?:^|[\s`"'=(:])~([A-Za-z_][\w.-]*)[/\\]/g)].some(m => !PLACEHOLDER.test(m[1]))],
  ['Linux home path', s => [...s.matchAll(/(?:^|[\s`"'=(:])\/home\/([^/\s`"')]+)/g)].some(m => !PLACEHOLDER.test(m[1]))],
  // Device-local roots: the superuser home, mounted volumes, macOS per-user temp/cache and agent scratch directories.
  ['device-local path', s => /(?:^|[\s`"'=(:])\/(?:root|Volumes\/[^/\s`"')]+|private\/(?:tmp|var)|var\/folders)(?=[/\s`"')]|$)/.test(s)
    || /(?:^|[\s`"'=(:])\/tmp\/[A-Za-z][\w.]*-\d+(?=[/\s`"')]|$)/.test(s)],
  ['private network address', s => [...s.matchAll(/(?<![\w.@-])(\d{1,3}(?:\.\d{1,3}){3})(?![\w.])/g)].some(m => privateIPv4(m[1]))],
  ['local service URL', s => /\b(?:https?|wss?):\/\/(?:localhost|[^/\s:]+\.local)(?=[:/\s]|$)/i.test(s)
    // Bare or schemeless forms: localhost:<port>, 0.0.0.0, the Docker host alias and mDNS/LAN/internal names.
    || /(?<![\w.-])localhost:\d{2,5}\b|(?<![\w.])0\.0\.0\.0(?![\w.])|\bhost\.docker\.internal\b/i.test(s)
    || /(?<![\w.-])[A-Za-z0-9][\w-]*(?:\.[\w-]+)*\.(?:local|lan|internal|localdomain|home\.arpa)(?![\w-])(?:(?!\/)|(?=:\d{2,5}\b))/i.test(s)
    // A single-label host behind a scheme (`http://name:port/`), unless it is a placeholder.
    || [...s.matchAll(/\b(?:https?|wss?):\/\/([A-Za-z][\w-]*)(?::\d{1,5})?(?=[/\s?#)\]>"'`]|$)/gi)].some(m => !NOT_A_HOST.test(m[1]))],
  // `user@host` with a single-label host: an SSH target, not an email address (those carry a dotted domain).
  ['ssh target', s => [...s.matchAll(/(?<![\w.%+:/@-])([A-Za-z_][\w.-]*)@([A-Za-z][\w-]*)(?![\w.@-])/g)].some(m => !PLACEHOLDER.test(m[1]) && !NOT_A_HOST.test(m[2]))],
  // Unique-local (fc00::/7) and link-local (fe80::/10) literals, bracketed or not, and the bracketed loopback. A
  // bracket that follows a name, `]` or `)` is an index or slice (`xs[::1]`, `s[a:f]`), never an address.
  ['private IPv6 address', s => /(?<![\w])(?:f[cd][\da-f]{2}|fe[89ab][\da-f]):[\da-f:]+|(?<![\w\])])\[::1\]/i.test(s)],
  ['local process identifier', s => [...s.matchAll(/\bPID[\s:=#]*(\d+)\b/gi)].some(m => Number(m[1]) > 1)],
  ['operational app identifier', s => /\bap-[A-Za-z0-9]{16,}\b/.test(s)],
];

// Machine names, nicknames and usernames no pattern can know: an optional private denylist, one term per line
// ('#' comments). Read from $PUBLICATION_DENYLIST or the ignored .local/publication-denylist.txt; never tracked.
const DEFAULT_DENYLIST = fileURLToPath(new URL('../../.local/publication-denylist.txt', import.meta.url));
export function loadDenylist(file = process.env.PUBLICATION_DENYLIST || DEFAULT_DENYLIST, read = readFileSync) {
  if (!file || !existsSync(file)) return [];
  return read(file, 'utf8').split(/\r?\n/).map(l => l.replace(/#.*/, '').trim().toLowerCase()).filter(t => t.length >= 3);
}
let cachedDenylist;
const defaultDenylist = () => (cachedDenylist ??= loadDenylist());

// Characters nobody sees (joiners, fillers, tags, variation selectors) or that change the direction of what is read:
// one inside a value hides it from a rule, and a run of them can carry words. Taken out before the rules run, with the
// control characters, and reported, but for the few an ordinary text needs: an emoji's own joiner and presentation
// selector, the three flags spelt with tags, and the joiners of scripts written with them. Control characters are taken
// out and not reported: a program's log is full of colour codes.
const UNSEEN = /[\p{Default_Ignorable_Code_Point}\p{Cf}\u2800]/gu;
const CONTROL = /\x1b\[[0-?]*[ -/]*[@-~]|[\0-\x08\x0b\x0c\x0e-\x1f\x7f-\x9f]/g; // a terminal's colour code whole
const JOINED = String.raw`[\p{scx=Arab}\p{scx=Syrc}\p{scx=Mong}\p{scx=Nkoo}\p{scx=Deva}\p{scx=Beng}\p{scx=Guru}\p{scx=Gujr}\p{scx=Orya}\p{scx=Taml}\p{scx=Telu}\p{scx=Knda}\p{scx=Mlym}\p{scx=Sinh}\p{scx=Khmr}]`;
const NEEDED = new RegExp([
  String.raw`(?<=[\p{Emoji}\p{Extended_Pictographic}])[\ufe0e\ufe0f]`,
  String.raw`(?<=[\p{Extended_Pictographic}\p{Emoji_Modifier}]\ufe0f?)\u200d(?=\p{Extended_Pictographic})`,
  String.raw`(?<=\u{1f3f4})\u{e0067}\u{e0062}(?:\u{e0065}\u{e006e}\u{e0067}|\u{e0073}\u{e0063}\u{e0074}|\u{e0077}\u{e006c}\u{e0073})\u{e007f}`,
  String.raw`[\u200c\u200d](?<=${JOINED}\p{M}{0,4}.)(?=${JOINED})`,
  String.raw`[\u0600-\u0605\u06dd\u08e2]`, // Arabic number signs: format characters that are drawn
].join('|'), 'gu');
export const UNSEEN_RULE = 'invisible or direction-changing characters';
const plain = s => s.replace(UNSEEN, '').replace(CONTROL, '');

/** Keys and strings are checked after JSON decoding, including escaped paths. No fixture bypass in public text. */
export function publicationFindings(value, { denylist = defaultDenylist() } = {}) {
  const findings = new Set();
  const visit = v => {
    if (typeof v === 'string') {
      // Decode valid escape runs independently: a prose percent sign must not hide an encoded path later on.
      const decode = s => {
        for (let pass = 0; pass < 2; pass++) s = s.replace(/(?:%[\da-f]{2})+/gi, part => {
          try { return decodeURIComponent(part); } catch { return part; }
        });
        return s;
      };
      const decoded = decode(v), seen = plain(decode(plain(v))), forms = [...new Set([v, decoded, seen])];
      if (forms.some(s => s.replace(NEEDED, '').search(UNSEEN) >= 0)) findings.add(UNSEEN_RULE);
      for (const [rule, test] of rules) if (forms.some(s => test(s))) findings.add(rule);
      for (const [rule, shape] of keyShapes()) if (forms.some(s => shape.test(s))) findings.add(rule);
      const lower = seen.toLowerCase();
      if (denylist.some(term => lower.includes(term))) findings.add('private denylist term');
    } else if (Array.isArray(v)) v.forEach(visit);
    else if (v && typeof v === 'object') for (const [key, item] of Object.entries(v)) { visit(key); visit(item); }
  };
  visit(value);
  return [...findings];
}

const ADVICE = 'Replace device details with repository-relative paths or neutral placeholders; keep operational mappings private.';

export function assertPublishable(value) {
  const problems = publicationFindings(value);
  if (problems.length) throw new Error(`Publication blocked: ${problems.join(', ')}. ${ADVICE}`);
}

/** A payload that could not be read as text, so nothing can be said of it. `message` says why, never what it holds. */
export class NotChecked extends Error { code = 'publication.not-checked'; }

/** A payload's bytes as text: UTF-8 with no NUL, or `NotChecked`. Nothing is replaced or guessed. */
export function textOf(bytes) {
  if (typeof bytes === 'string') return bytes;
  if ((bytes[0] === 0xff && bytes[1] === 0xfe) || (bytes[0] === 0xfe && bytes[1] === 0xff)) throw new NotChecked('not checked: UTF-16 text; save it as UTF-8');
  let text;
  try { text = new TextDecoder('utf-8', { fatal: true }).decode(bytes); } catch { throw new NotChecked('not checked: not UTF-8 text (a picture, a clip or another binary file is inspected by eye)'); }
  if (text.includes('\0')) throw new NotChecked('not checked: it holds NUL bytes (a binary file, or UTF-16 text; save text as UTF-8)');
  return text;
}

const isJson = file => /\.json$/i.test(file), isLines = file => /\.(jsonl|ndjson)$/i.test(file);
function parsed(text, file, json) {
  try {
    if (json || isJson(file)) return JSON.parse(text);
    if (isLines(file)) return text.split(/\r?\n/).filter(line => line.trim()).map(line => JSON.parse(line));
  } catch { throw new NotChecked('not checked: invalid JSON'); } // the parser's own words quote the text
  return text;
}
export const readPublication = (file, read = readFileSync, { json = false } = {}) => parsed(textOf(read(file)), file, json);

/** What a payload's text holds: `[{ rule, lines }]`, by line and never by value; no line for what only shows across
 *  several. In JSON each key and string is read decoded, and its line is the one it begins on. */
export function publicationReport(text, file = '', options) {
  const found = publicationFindings(parsed(text, file), options).map(rule => ({ rule, lines: [] }));
  if (!found.length) return found;
  const mark = (value, line) => { for (const rule of publicationFindings(value, options)) found.find(f => f.rule === rule)?.lines.push(line); };
  const quoted = isJson(file) || isLines(file);
  text.split(/\r?\n/).forEach((line, k) => {
    if (!quoted) mark(line, k + 1);
    else for (const [token] of line.matchAll(/"[^"\\]*(?:\\.[^"\\]*)*"/g)) mark(JSON.parse(token), k + 1); // a JSON string holds no line break
  });
  return found.map(f => ({ rule: f.rule, lines: [...new Set(f.lines)] }));
}
const LINES_SAID = 10;
const at = ({ rule, lines }) => (lines.length ? `${rule} (line${lines.length > 1 ? 's' : ''} ${lines.slice(0, LINES_SAID).join(', ')}${lines.length > LINES_SAID ? ` and ${lines.length - LINES_SAID} more` : ''})` : `${rule} (across lines)`);

if (isMain(import.meta.url)) {
  help(import.meta.url);
  const files = process.argv.slice(2);
  if (!files.length) { console.error('usage: publication.mjs <outgoing.md> <proof.json> ...'); process.exitCode = 2; }
  else {
    keyShapes(); // first: with the scanner's rules unread nothing can be called checked, and this says so and stops
    const empty = []; // passed, but only because there was nothing to check: said, so a wrong file name is noticed
    for (let i = 0; i < files.length; i++) {
      let said;
      try {
        const text = textOf(readFileSync(files[i])), report = publicationReport(text, files[i]);
        if (!text.trim()) empty.push(i + 1);
        if (report.length) said = `Publication blocked: ${report.map(at).join(', ')}. ${ADVICE}`;
      } catch (e) { said = e instanceof NotChecked ? e.message : `not checked: could not read payload (${e.code ?? e.name})`; }
      if (said) { console.error(`Payload ${i + 1}: ${said}`); process.exitCode = 1; }
    }
    if (!process.exitCode) console.log(`Publication check: ${files.length} payload(s) passed. ${empty.length ? `Empty, with no text to check: payload${empty.length > 1 ? 's' : ''} ${empty.join(', ')}. ` : ''}Not looked for: Soul and world ids. Not read: pictures, clips, sound and file metadata; inspect them yourself.`);
  }
}
