// #11506: Build's Undo and Redo reach what was made by hand on this page and nothing else. The world here keeps edits as
// the engine does (`replica::edit::kept`): an edit's number is the first entry of its last write, so it is another one
// after each undo and redo, and a number that is not there to turn is refused `undo.not-kept`.
import { strict as assert } from 'node:assert';
import { test } from 'node:test';
import { HandEdits, handEdits, keyTurns, turnByHand, type Which } from './hand-edits.ts';

class World {
  private seq = 0; edits: { what: string; first: number; undone: boolean }[] = []; asked = 0; stays = new Set<string>();
  private write() { const at = this.seq; this.seq += 3; return [at + 2, at, at + 1]; }
  make(what: string) { const entries = this.write(); this.edits.push({ what, first: Math.min(...entries), undone: false }); return entries; }
  async turn(which: Which, of?: number) {
    this.asked++;
    const e = this.edits.find((x) => x.first === of && x.undone === (which === 'redo')); if (!e) throw new Error('Refused: undo.not-kept');
    if (this.stays.has(e.what)) return { said: `${e.what} stays`, entries: [] };
    const entries = this.write(); e.first = Math.min(...entries); e.undone = which === 'undo';
    return { said: `${which} ${e.what}`, entries };
  }
  stand() { return this.edits.filter((e) => !e.undone).map((e) => e.what).join(' '); }
}
const page = () => { const w = new World(), c = Promise.resolve(w), h = handEdits(c); return { w, h, hand: (what: string) => h.did(w.make(what)), press: (which: Which) => turnByHand(c, which) }; };

test('undo and redo go through what was made by hand, and pass by what the agent makes in between', async () => {
  const { w, hand, press } = page();
  hand('bench'); w.make('agent-house'); hand('lamp'); w.make('agent-road');
  assert.equal(await press('undo'), 'undo lamp'); assert.equal(await press('undo'), 'undo bench');
  assert.equal(w.stand(), 'agent-house agent-road');
  assert.equal(await press('undo'), null, 'the agent\'s stay, and the world is not even asked');
  assert.equal(w.asked, 2);
  assert.equal(await press('redo'), 'redo bench'); assert.equal(await press('redo'), 'redo lamp'); assert.equal(await press('redo'), null);
  assert.equal(await press('undo'), 'undo lamp', 'and once more, by its newest number');
  assert.equal(w.stand(), 'bench agent-house agent-road');
});

test('a new edit by hand leaves nothing to redo; one that wrote nothing changes nothing', async () => {
  const { h, hand, press } = page();
  hand('bench'); await press('undo'); assert.deepEqual([h.undos(), h.redos()], [0, 1]);
  h.did([]); assert.deepEqual([h.undos(), h.redos()], [0, 1]);
  hand('lamp'); assert.deepEqual([h.undos(), h.redos()], [1, 0]); assert.equal(await press('redo'), null);
});

test('one undone elsewhere since is passed over for the one before it; one that stays as it is does not stand in the way', async () => {
  const { w, h, hand, press } = page();
  hand('bench'); hand('lamp'); hand('tree');
  await w.turn('undo', w.edits[2]!.first); // in God Mode, or by the agent
  assert.equal(await press('undo'), 'undo lamp'); assert.equal(w.stand(), 'bench');
  w.stays.add('bench');
  assert.equal(await press('undo'), 'bench stays'); assert.deepEqual([h.undos(), h.redos()], [0, 1], 'only the lamp can be redone');
});

test('a refusal for another reason is said, and the edit can be tried again', async () => {
  const h = new HandEdits(); h.did([7]); let refused = true;
  const world = Promise.resolve({ turn: async () => { if (refused) throw new Error('Refused: edit.terrain-under-soul'); return { said: 'undone', entries: [9] }; } });
  await assert.rejects(turnByHand(world, 'undo', h), /terrain-under-soul/); assert.equal(h.undos(), 1);
  refused = false; assert.equal(await turnByHand(world, 'undo', h), 'undone'); assert.equal(h.next('redo'), 9);
});

test('the bar is told of each change, and the keys', () => {
  const h = new HandEdits(); let n = 0; const stop = h.watch(() => { n++; });
  h.did([1]); h.turned('undo', [2]); stop(); h.did([3]); assert.equal(n, 2);
  const key = (key: string, ...held: string[]) => keyTurns({ key, ctrlKey: held.includes('ctrl'), metaKey: held.includes('cmd'), shiftKey: held.includes('shift'), altKey: held.includes('alt') });
  assert.deepEqual([key('z', 'ctrl'), key('z', 'cmd'), key('Z', 'cmd', 'shift'), key('y', 'ctrl')], ['undo', 'undo', 'redo', 'redo']);
  assert.deepEqual([key('z'), key('z', 'ctrl', 'alt'), key('y', 'cmd'), key('x', 'ctrl'), key('z', 'ctrl', 'cmd')], [null, null, null, null, null]);
});
