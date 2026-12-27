// #10932: a kind has at most so many roles, each by a short plain word, as the world refuses a new one
// (`replica::kinds::defined`, `a_new_activity_has_a_most_of_roles_and_short_names_for_them`).
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import * as F from './format.mjs';

const choir = names => ({
  format: 'souls-entry/1', kind: 'yard:choir', owner: 'thing', geometry: { bounds_mm: [300, 300, 300] },
  links: Object.fromEntries(names.map((n, k) => [n, { n: k + 1, from: 'body', most: 1, audience: { rule: 'everyone' } }])),
  roles: { ...Object.fromEntries(names.map(n => [n, { need: 'optional', places: { in: 'here', within_mm: 3000 } }])), lasts_s: 90 },
});
const said = names => F.validateEntry(choir(names)).map(e => `${e.path}: ${e.reason}`).filter(e => e.startsWith('roles'));
const many = n => Array.from({ length: n }, (_, k) => `singer_${k}`);

test('#10932: an activity has at most twelve roles, their names at most 32 letters', () => {
  assert.deepEqual(said(many(F.ROLES_MOST)), []);
  assert.deepEqual(said(['a'.repeat(F.ROLE_NAME_MOST), 'other']), []);
  assert.match(said(many(F.ROLES_MOST + 1)).join(), /13 roles; an activity has at most 12/);
  assert.match(said(['a'.repeat(F.ROLE_NAME_MOST + 1), 'other']).join(), /a role's name is a short plain word, 32 letters at most/);
  const rust = readFileSync(new URL('../../v2/crates/replica/src/kinds/defined.rs', import.meta.url), 'utf8');
  for (const name of ['ROLES_MOST', 'ROLE_NAME_MOST']) assert.match(rust, new RegExp(`pub const ${name}: usize = ${F[name]};`));
});
