// What a message to the creator's agent is about (message-about.ts): only what is chosen and still there, by the ids
// commands take, as the message's last line; the words are never cut for it.
import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import type { BuildNode } from '../v2-engine/creator-build.ts';
import { LINE_BYTES, MESSAGE_BYTES, aboutOf, choose, chosen, partsOf, withAbout, wordsOf, type About } from './message-about.ts';

const S = '1a'.repeat(16);
const nodes = new Map<string, BuildNode>([
  [`${S}.3`, { id: `${S}.3`, kind: `eden:park_bench@1220${'ab'.repeat(32)}`, parent: `${S}.2`, texts: { 4: 'green\nbench' } }],
  [`${S}.4`, { id: `${S}.4`, kind: 'eden:lamp', parent: `${S}.2` }],
]);
const view: About['view'] = { from: [0.123456, 8, 9], to: [4, 0, -2] };

test('a chosen thing goes by its id as commands take it, its name on one line and its kind; one not in the world does not go', () => {
  assert.deepEqual(aboutOf({ selected: `${S}.3` }, nodes), { selected: [{ id: `${S}-3`, name: 'green bench', kind: 'eden:park_bench' }] });
  assert.deepEqual(aboutOf({ selected: `${S}.4` }, nodes), { selected: [{ id: `${S}-4`, kind: 'eden:lamp' }] });
  for (const [c, n] of [[{ selected: `${S}.9` }, nodes], [{ selected: `${S}.3` }, null], [null, nodes]] as const) assert.equal(aboutOf(c, n), null);
  assert.deepEqual(aboutOf({ selected: `${S}.9`, box: [0.001, 1, 2, 3], point: [1.005, 0.2, 3] }, nodes), { box: [0, 1, 2, 3], point: [1, 0.2, 3] });
});

test('the parts are told in words, so nothing goes unseen', () => {
  assert.deepEqual(partsOf({ ...aboutOf({ selected: `${S}.3`, box: [0, 1, 2, 3], point: [1, 0, 3] }, nodes), view }).map((p) => [p.key, p.words]),
    [['selected', 'green bench'], ['box', 'the box you drew'], ['point', 'the spot you clicked'], ['view', 'your view']]);
  assert.deepEqual(partsOf(aboutOf({ selected: `${S}.4` }, nodes)).map((p) => p.words), ['lamp']);
  assert.deepEqual(partsOf(null), []);
});

test('the line is the last one, and the log shows the words without it', () => {
  const sent = withAbout('make THAT\none red', { ...aboutOf({ selected: `${S}.3` }, nodes), view });
  assert.equal(sent, `make THAT\none red\nabout: {"selected":[{"id":"${S}-3","name":"green bench","kind":"eden:park_bench"}],"view":{"from":[0.12,8,9],"to":[4,0,-2]}}`);
  assert.deepEqual(wordsOf(sent), { text: 'make THAT\none red', about: 'green bench · your view' });
  for (const text of ['make it red', 'x\nabout: the bench', 'x\nabout: {broken}', `${sent}\nand now this`]) assert.deepEqual(wordsOf(text), { text });
  assert.equal(withAbout('make it red', null), 'make it red');
});

test('a message with little room loses the view first, then the names, then the line; never a word', () => {
  const about = { ...aboutOf({ selected: `${S}.3` }, nodes), view }, full = withAbout('x', about), size = (t: string) => new TextEncoder().encode(t).length;
  for (const [room, has] of [[size(full) - 1, ['green bench', 'view']], [size(full) - 2, ['green bench']], [90, [`${S}-3`]], [20, []]] as const) {
    const words = 'w'.repeat(MESSAGE_BYTES - room), sent = withAbout(words, about);
    assert.ok(sent.startsWith(words) && size(sent) <= MESSAGE_BYTES);
    const line = sent.slice(words.length);
    for (const h of has) assert.ok(line.includes(h), `${room}: ${h}`);
    if (room < size(full) - 1) assert.ok(!line.includes('view'));
    if (!has.length) assert.equal(line, '');
  }
  const many = { selected: Array.from({ length: 12 }, (_, i) => ({ id: `${S}-${i}`, name: 'n'.repeat(60) })) };
  assert.ok(size(withAbout('x', many)) <= LINE_BYTES + 2 && withAbout('x', many).includes(`${S}-11`));
});

test('a choice is one until it is sent or let go; an empty one is none', () => {
  choose({ selected: `${S}.3` }); assert.deepEqual(chosen(), { selected: `${S}.3` });
  choose({}); assert.equal(chosen(), null);
});
