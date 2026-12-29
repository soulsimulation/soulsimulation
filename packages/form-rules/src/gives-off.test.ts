import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import { checkGivesOff, drawable, givesOff, LIKES, type GivesOffRow } from './gives-off.ts';

const kettle: GivesOffRow = { like: 'steam', from: [180, 240, 0], field: 'heat', range: [80_000, 100_000], to: [0, 1000] };
const heat = { heat: { type: 'int', min: 0, max: 100_000 } };

test('a row that says only what and where is whole, for each of the four', () => {
  for (const like of LIKES) {
    assert.deepEqual(checkGivesOff([{ like, from: [0, 100, 0] }]), []);
    const [g] = givesOff([{ like, from: [0, 100, 0] }], { state: {} });
    assert.equal(g.amount, 1000);
    for (const k of ['color', 'glow', 'size_mm', 'spread_mm', 'rise_mm_s', 'out_mm_s', 'lasts_ms', 'over', 'falls'] as const) assert.notEqual(g[k], undefined, `${like} ${k}`);
  }
});
test('it steams only while the kettle boils, by a number, a word or a yes', () => {
  assert.deepEqual(checkGivesOff([kettle], heat), []);
  assert.deepEqual([20_000, 80_000, 90_000, 100_000].map((v) => givesOff([kettle], { state: { heat: v } })[0].amount), [0, 0, 500, 1000]);
  assert.equal(givesOff([kettle], { state: {} })[0].amount, 0, 'nothing known: nothing given off');
  const lit: GivesOffRow = { like: 'smoke', from: [0, 0, 0], field: 'lit', at: { true: 700, false: 0 } };
  assert.deepEqual([true, false].map((v) => givesOff([lit], { state: { lit: v } })[0].amount), [700, 0]);
  const forge: GivesOffRow = { like: 'sparks', from: [0, 0, 0], field: 'work', at: { hammer: 1000 } };
  assert.deepEqual(['hammer', 'rest'].map((v) => givesOff([forge], { state: { work: v } })[0].amount), [1000, 0]);
});
test('a field that changes with time is read at the moment asked', () => {
  const state = { heat: { value: 80_000, per_s: 1000, set_us: 0 } };
  assert.deepEqual([0, 10_000_000].map((now_us) => givesOff([kettle], { state, now_us, fields: heat })[0].amount), [0, 500]);
});
test('drops and sparks fall; with a speed of their own they keep it', () => {
  assert.equal(givesOff([{ like: 'drops', from: [0, 0, 0] }], { state: {} })[0].falls, true);
  const [petals] = givesOff([{ like: 'drops', from: [0, 3000, 0], color: '#f4b6c8', rise_mm_s: -400 }], { state: {} });
  assert.deepEqual([petals.falls, petals.rise_mm_s, petals.color], [false, -400, '#f4b6c8']);
  assert.equal(givesOff([{ like: 'steam', from: [0, 0, 0] }], { state: {} })[0].falls, false);
});
test('what is wrong is named with its place, and the other rows are drawn', () => {
  const said = (r: unknown, f?: Parameters<typeof checkGivesOff>[1]) => checkGivesOff([r], f).join('; ');
  assert.match(said({ like: 'fog', from: [0, 0, 0] }), /gives_off\.0\.like: one of steam, smoke, sparks, drops/);
  assert.match(said({ like: 'steam' }), /\.from: the spot/);
  assert.match(said({ like: 'steam', from: [0, 0.5, 0] }), /\.from/);
  assert.match(said({ like: 'steam', from: [0, 0, 0], colour: '#ffffff' }), /\.colour: not a word of gives_off; it has like, from/);
  assert.match(said({ like: 'steam', from: [0, 0, 0], amount: 2000 }), /\.amount: a whole number, 0 to 1000/);
  assert.match(said({ ...kettle, amount: 500 }, heat), /not both/);
  assert.match(said(kettle, { hot: { type: 'bool' } }), /gives_off\.0\.field: names a state field/);
  assert.match(said({ like: 'steam', from: [0, 0, 0], range: [0, 1] }), /\.range: only with a field/);
  assert.match(checkGivesOff(Array(9).fill({ like: 'steam', from: [0, 0, 0] })).join(), /more than 8 rows/);
  assert.match(checkGivesOff({}).join(), /is a list/);
  const near = (r: object) => checkGivesOff([{ like: 'steam', ...r }], undefined, [2000, 1000, 2000]).join('; ');
  assert.equal(near({ from: [4000, 4000, -4000] }), ''); assert.match(near({ from: [4001, 0, 0] }), /\.from: at most 3000 mm outside/); assert.match(near({ from: [0, -3001, 0] }), /outside/);
  assert.match(near({ from: [3000, 0, 0], over: [2002, 0] }), /outside/); assert.equal(near({ from: [0, 0, 0], over: [8000, 8000] }), '');
  assert.match(said({ like: 'smoke', from: [0, 0, 0], rise_mm_s: 20_000, lasts_ms: 30_000 }), /\.lasts_ms: one would go 600 m, 60 at most/); assert.equal(said({ like: 'smoke', from: [0, 0, 0], rise_mm_s: 6000 }), '');
  assert.deepEqual(drawable([{ like: 'fog', from: [0, 0, 0] }, kettle]), [kettle]);
  assert.deepEqual([drawable(undefined), drawable('smoke')], [[], []]);
});
