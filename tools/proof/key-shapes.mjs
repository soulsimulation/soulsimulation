// The shapes of keys and tokens the publication check looks for (publication.mjs): `[rule, pattern]`.
//
// The secret scanner's own rules (`.gitleaks.toml`, run on every commit) are read from its file, so a token shape added
// there is looked for here too. That file also turns on the scanner's built-in rules, which live in its program and
// not in this repository: KNOWN is the short list of those that matter in a text, under the scanner's names where it
// has one, with the token shapes of `tools/playtest/cloud/secret-guard.sh` (publication.test.mjs holds the two to the
// same samples). A new shape of ours goes in `.gitleaks.toml`. The scanner's allowed fixtures are not allowed here.
import { readFileSync } from 'node:fs';

const CONFIG = new URL('../../.gitleaks.toml', import.meta.url);

// Each begins with a fixed prefix no letter, digit, `_` or `-` comes before, so a long line is read once.
const KNOWN = [
  ['private-key', /-----BEGIN[ A-Z0-9_-]{0,60}PRIVATE KEY(?: BLOCK)?-----/],
  ['soul-token', /(?<![\w-])(?:soul-[a-f0-9]{32}-\d+\.[\w-]{16,}|sacct_[\w-]{20,})/],
  ['github-token', /(?<![\w-])(?:gh[pousr]_[A-Za-z0-9]{30,}|github_pat_\w{30,})/],
  ['model-provider-key', /(?<![\w-])sk-(?:(?:ant|or|proj|svcacct|admin)-[\w-]{20,}|[A-Za-z0-9]{32,})/],
  ['slack-token', /(?<![\w-])xox[abeoprs]-[A-Za-z0-9-]{20,}/],
  ['aws-access-token', /(?<![\w-])(?:AKIA|ASIA|ABIA|ACCA)[0-9A-Z]{16}/],
  ['gcp-api-key', /(?<![\w-])AIza[\w-]{35}/],
  ['stripe-access-token', /(?<![\w-])[sr]k_(?:live|test|prod)_[A-Za-z0-9]{10,}/],
  ['npm-access-token', /(?<![\w-])npm_[A-Za-z0-9]{36}/],
  ['huggingface-access-token', /(?<![\w-])hf_[A-Za-z0-9]{30,}/],
  ['webhook-url', /\/\/(?:hooks\.slack\.com\/(?:services|workflows)\/[\w/+-]{30,}|(?:\w+\.)?discord(?:app)?\.com\/api\/webhooks\/\d+\/[\w-]{30,})/i],
  ['jwt', /(?<![\w-])eyJ[\w-]{14,}\.eyJ[\w-]{14,}\.[\w-]{10,}/],
  ['authorization-header', /\bBearer\s+(?=[^\s\d]*\d)[\w.~+/=-]{20,}/i],
];

/** The content rules a gitleaks configuration holds, as `[id, pattern]`. A rule for a file's name alone has none. */
export function configuredShapes(toml) {
  const shapes = [];
  for (const block of toml.split(/^(?=\[\[?)/m)) {
    if (!/^\[\[rules\]\]\s*$/m.test(block)) continue;
    const id = /^id\s*=\s*"([^"]+)"/m.exec(block)?.[1], regex = /^regex\s*=\s*'''([\s\S]*?)'''/m.exec(block)?.[1];
    if (!id) throw new Error('a rule of .gitleaks.toml has no id that was read');
    if (/^regex\s*=/m.test(block) && regex === undefined) throw new Error(`the pattern of .gitleaks.toml's rule ${id} was not read`);
    if (regex !== undefined) shapes.push([id, regex.startsWith('(?i)') ? new RegExp(regex.slice(4), 'i') : new RegExp(regex)]);
  }
  if (!shapes.length) throw new Error('no rule was read from .gitleaks.toml');
  return shapes;
}

let shapes;
/** Every shape, read once. Throws when the scanner's file is missing or not understood: then nothing is checked. */
export const keyShapes = () => (shapes ??= [...configuredShapes(readFileSync(CONFIG, 'utf8')), ...KNOWN].map(([rule, re]) => [`key or token (${rule})`, re]));
