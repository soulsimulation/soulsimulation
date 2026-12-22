// #9293: `looks.shape.laid`, the records of a list field drawn in the cells of a grid; each refusal is by name.
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import * as F from './format.mjs';

const chess = () => JSON.parse(readFileSync(new URL('../../content/kinds/games/chess_table.json', import.meta.url), 'utf8'));
const p = 'looks.shape.laid';
const refused = (change, path, name) => {
  const e = chess(); change(e.looks.shape.laid, e);
  const errors = F.validateEntry(e);
  assert.ok(errors.some(x => x.path === path && x.reason.startsWith(name)), `expected ${name} at ${path}, got ${JSON.stringify(errors)}`);
};

test('#9293: the chess table lays its pieces out on the squares of its own shape, a1 dark at the left hand of white', () => {
  const e = chess(), {laid, shapes} = e.looks.shape;
  assert.deepEqual(F.validateEntry(e), []);
  const cream = new Set(shapes.filter(s => s.tint === 'cream').map(s => `${s.at[0]},${s.at[2]}`));
  assert.equal(cream.size, 32);
  for (let n = 0; n < 64; n++) {
    const c = n % laid.columns, r = Math.floor(n / laid.columns), at = laid.first.map((v, i) => v + c * laid.column[i] + r * laid.row[i]);
    assert.equal(cream.has(`${at[0]},${at[2]}`), (c + r) % 2 === 1, `square ${n}`);
  }
  // Check both winner markers upright and folded against the rim.
  const edge = laid.columns * Math.abs(laid.column[0]) / 2;
  const [top] = shapes;
  for (const {part, at: angles} of e.looks.table) {
    const {at, size, pivot} = shapes.find(s => s.role === part);
    for (const turn of Object.values(angles)) {
      const a = turn * Math.PI / 180000;
      for (const dx of [-1, 1]) for (const dy of [-1, 1]) {
        const x = at[0] + dx * size[0] / 2 - pivot[0], y = at[1] + dy * size[1] / 2 - pivot[1];
        const distance = Math.abs(pivot[0] + x * Math.cos(a) - y * Math.sin(a));
        assert.ok(distance >= edge && distance <= top.size[0] / 2, part);
        assert.ok(pivot[1] + x * Math.sin(a) + y * Math.cos(a) >= top.at[1] + top.size[1] / 2, part);
      }
    }
  }
  // who looks along +z from white's seat has +x at the left hand
  assert.ok(e.slots.white_seat.at_mm[2] < laid.first[2] && laid.first[0] > 0);
  for (const [, form] of Object.entries(e.forms)) for (const x of form.effects ?? []) if (x.field === 'pieces') for (const r of x.to) assert.ok(laid.values[r.piece], `piece ${r.piece} is drawn`);
});

test('#9293: a list that is missing or not for everyone, a record field that is no number, a look or a colour nobody has', () => {
  refused(l => { l.field = 'turn'; }, `${p}.field`, 'kind.laid-no-list:');
  refused((l, e) => { e.state.pieces.audience = {rule: 'creator'}; }, `${p}.field`, 'kind.laid-not-public:');
  refused(l => { l.cell = 'place'; }, `${p}.cell`, 'kind.laid-no-number:');
  refused(l => { l.values[1].look = 'duke'; }, `${p}.values.1.look`, 'kind.laid-no-look:');
  refused(l => { l.values[1].tint = 'gold'; }, `${p}.values.1.tint`, 'kind.laid-no-tint:');
  refused(l => { l.columns = 0; }, `${p}.columns`, 'cells in a row');
  refused(l => { l.first = [0, 0]; }, `${p}.first`, 'three whole');
  refused(l => { l.looks.pawn[0].when = '@turn=white'; }, `${p}.looks.pawn`, 'one to eight shapes');
});
