// what the panels leave of the world, and what the status row says when they leave nothing
import test from 'node:test';
import assert from 'node:assert/strict';
import { edgeInsets, type Overlay } from './viewer-insets.ts';
import { heldLabel, reasonDelayMs } from './viewer-arrival.ts';
import { viewportNote, visibleViewport } from '../world/WorldViewport.ts';

type Box = [left: number, top: number, width: number, height: number];
type Fake = Overlay & { parentElement: Fake | null };
const rect = ([left, top, width, height]: Box) => ({ left, top, width, height, right: left + width, bottom: top + height }) as DOMRect;
/** An element with one or more classes, a box and the element it lies in. */
function el(classes: string, box: Box, parent: Fake | null = null): Fake {
  const own = classes.split(' ').map((c) => '.' + c), matches = (s: string) => s.split(',').some((x) => own.includes(x.trim()));
  return { hidden: false, dataset: {}, matches, parentElement: parent, getBoundingClientRect: () => rect(box),
    closest: (s) => (matches(s) ? {} : parent?.closest(s) ?? null) };
}
const wide = { getBoundingClientRect: () => rect([0, 0, 1280, 800]) }, middle = { getBoundingClientRect: () => rect([0, 0, 760, 800]) }, phone = { getBoundingClientRect: () => rect([0, 0, 390, 844]) };

test('a conversation on the card of a Soul leaves the world as much room as the panel alone does', () => {
  const panel = el('human-panel', [934, 64, 330, 620]), hud = el('world-hud', [0, 0, 1280, 52]), card = el('dialogue-dock dlg-card', [955, 159, 288, 205], panel);
  assert.deepEqual(edgeInsets(wide, [hud, panel], true, false), { top: 52, right: 346 });
  assert.deepEqual(edgeInsets(wide, [hud, panel, card], true, false), { top: 52, right: 346 });
  const half = el('human-panel', [414, 64, 330, 620]);
  assert.deepEqual(edgeInsets(middle, [half, el('dialogue-dock dlg-card', [435, 159, 288, 205], half)], true, false), { right: 346 });
  const sheet = el('human-panel', [8, 520, 374, 316]);
  assert.deepEqual(edgeInsets(phone, [sheet, el('dialogue-dock dlg-card', [25, 621, 340, 133], sheet)], true, true), { bottom: 324 });
  assert.equal(viewportNote(1280, 800, edgeInsets(wide, [hud, panel, card], true, false)), null, 'the world is seen: no note');
  assert.ok(visibleViewport(1280, 800, edgeInsets(wide, [hud, panel, card], true, false))!.width > 900);
});

test('the card comes and goes, the panel closes and opens: only the panel counts', () => {
  const panel = el('human-panel', [934, 64, 330, 620]), card = el('dialogue-dock dlg-card', [955, 159, 288, 205], panel), gone = el('dialogue-dock dlg-card', [0, 0, 0, 0], panel);
  assert.deepEqual([[panel], [panel, card], [panel, gone]].map((o) => edgeInsets(wide, o, true, false)), [{ right: 346 }, { right: 346 }, { right: 346 }]);
  assert.deepEqual(edgeInsets(wide, [panel, card], false, false), {}, 'a closed panel takes its card along');
});

test('a conversation on the world itself still counts: a column at the left, a sheet at the foot of a phone', () => {
  assert.deepEqual(edgeInsets(wide, [el('human-panel', [934, 64, 330, 620]), el('dialogue-dock open contextual', [12, 62, 340, 300])], true, false), { right: 346, left: 352 });
  assert.deepEqual(edgeInsets(phone, [el('dialogue-dock open contextual', [8, 600, 374, 236])], true, true), { bottom: 244 });
});

const gap = 'No recording covers that moment; displaying the nearest recorded frame.', note = viewportNote(700, 800, { left: 352, right: 348 })!;

test('a view that is really covered: the label beside the sentence is true', () => {
  assert.equal(heldLabel(note), 'View hidden');
  assert.equal(heldLabel(gap), 'Catching up', 'another reason keeps its label');
});

test('a view that is really covered says so at once', () => {
  assert.equal(reasonDelayMs(note, null, false), 0);
  assert.equal(reasonDelayMs(gap, null, false), 4000, 'another reason still waits');
});
