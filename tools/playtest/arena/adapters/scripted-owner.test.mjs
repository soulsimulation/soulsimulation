// The scripted owner's rules (#751): what a script may say, and how a step takes words from the one before it.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { validateScript, matchRule, bindPrev } from './scripted-owner.mjs';

const SCRIPT = { rules: [
  { match: 'orchard', ack: 'Heading to the orchard', do: [['act', 'walk to the orchard']], close: 'open' },
  { match: 'pond', supersede: 'Owner changed the plan', do: [['act', 'walk to the pond', '--wait', '90'], ['say', 'At the pond']], result: 'At the pond' },
  { match: 'swim', do: [['act', 'swim across']] },
] };

test('validateScript names every problem and refuses commands the adapter owns', () => {
  assert.deepEqual(validateScript(SCRIPT), []);
  assert.deepEqual(validateScript(null), ['script.rules[] required']);
  const errs = validateScript({ rules: [{ match: '(', do: [['register', 'x']], close: 'later', extra: 1 }], other: 1 });
  assert.equal(errs.length, 5, errs.join('\n'));
  assert.ok(errs.some((e) => /adapter's own/.test(e)));
});

test('bindPrev reads own properties only, never the prototype chain', () => {
  const prev = JSON.parse('{"did_you_mean":[{"id":"walk:g-field"}],"n":3}');
  assert.deepEqual(bindPrev(['{{prev.did_you_mean[0].id}}', 'x{{prev.n}}'], prev), { args: ['walk:g-field', 'x3'] });
  for (const path of ['constructor.name', 'toString', 'did_you_mean[0].constructor.name', '__proto__.constructor.name', 'did_you_mean[0].id.length'])
    assert.match(bindPrev([`{{prev.${path}}}`], prev).error, /^unresolved/, path);
});

test('step options and {{prev}} placeholders are validated by field', () => {
  const v = (step, j = 1) => validateScript({ rules: [{ match: 'x', do: j ? [['status'], step] : [step] }] });
  assert.deepEqual(v(['act', 'x', { onRefused: 'continue' }]), []);
  assert.deepEqual(v(['act', 'x', { onRefused: 'ignore' }]), ['script.rules[0].do[1].onRefused: continue or fail']);
  assert.deepEqual(v(['act', 'x', { retry: 2 }]), ['script.rules[0].do[1].retry is unknown (step options: onRefused)']);
  assert.deepEqual(v(['act', { onRefused: 'continue' }, 'x']), ['script.rules[0].do: a list of eden.mjs argument lists'], 'options only at the end');
  assert.deepEqual(v(['act', '{{prev.did_you_mean[0].id}}'], 0), ['script.rules[0].do[0]: {{prev.did_you_mean[0].id}} needs a previous step']);
  assert.deepEqual(v(['act', '{{prev.a..b}}']), ['script.rules[0].do[1]: {{prev.a..b}} is not a path like prev.did_you_mean[0].id']);
});

test('matchRule: the first rule that fits the words, whatever their case, or none', () => {
  assert.equal(matchRule(SCRIPT, 'Go to the POND, then the orchard').supersede, undefined);
  assert.equal(matchRule(SCRIPT, 'to the pond').supersede, 'Owner changed the plan');
  assert.equal(matchRule(SCRIPT, 'dance'), null); assert.equal(matchRule(SCRIPT, undefined), null);
});
