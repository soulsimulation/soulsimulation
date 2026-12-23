// #9535: the stage a thing tells (`roles.now.stage`) goes back when those who began it have left. Nothing in a form says
// "the last one", so a stage set by joining, or by an act of one who has joined, is taken back by a leave of a role one holds at a time. A role several
// hold has no such leave: who is there and who has the floor is told by the links.
import test from 'node:test';
import assert from 'node:assert/strict';
import {readdirSync, readFileSync} from 'node:fs';

const KINDS = new URL('../../content/kinds/', import.meta.url);
const all = readdirSync(KINDS, {recursive: true}).filter((f) => f.endsWith('.json'))
  .map((f) => JSON.parse(readFileSync(new URL(f, KINDS), 'utf8'))).filter((e) => e?.forms);

const changes = (f, change) => (f.effects ?? []).filter((e) => e.change === change);

/** What is wrong with the stage `entry` tells, one line for each role whose joining, or whose own act, sets it with no leave to take it back. */
function stuck(entry) {
  const stage = entry.roles?.now?.stage, forms = Object.entries(entry.forms), out = [];
  if (!stage) return out;
  const sets = (f) => changes(f, 'set').filter((e) => e.field === stage).map((e) => e.to);
  for (const role of Object.keys(entry.roles).filter((r) => r !== 'now')) {
    const leaves = forms.filter(([, f]) => f.who?.link === role && changes(f, 'unlink').some((e) => e.link === role && e.from === 'actor'));
    const joins = forms.filter(([n, f]) => sets(f).length && !leaves.some(([l]) => l === n)
      && (f.who?.link === role || (f.who === 'anyone' && changes(f, 'link').some((e) => e.link === role && e.from === 'actor'))));
    if (!joins.length) continue;
    const begun = joins.flatMap(([, f]) => sets(f));
    const back = leaves.length > 0 && leaves.every(([, f]) => sets(f).some((v) => !begun.includes(v)));
    if (entry.links[role].most !== 1 || !back) out.push(`${entry.kind}: ${joins.map(([n]) => n).join(', ')} sets ${stage}, and nothing takes it back as the last ${role} leaves`);
  }
  return out;
}

test('#9535 the stage a thing tells is taken back when whoever began it leaves', () => {
  const lecture = all.find((e) => e.kind === 'eden:hall_lecture');
  assert.equal(lecture.roles.now.stage, 'phase');
  assert.deepEqual(stuck(lecture), [], 'one speaker, whose leave ends it');
  const as = (change) => { const e = structuredClone(lecture); change(e); return stuck(e).length; };
  assert.equal(as((e) => { e.links.speaker.most = 2; }), 1, 'two speakers: the first to leave would end it for the other');
  assert.equal(as((e) => { e.forms.step_down.effects = e.forms.step_down.effects.filter((x) => x.change !== 'set'); }), 1, 'a leave that says nothing of it');
  // #9938, an act of one who has joined: a round dealt by a player.
  const cards = structuredClone(all.find((e) => e.kind === 'eden:card_table'));
  cards.roles.now.stage = 'phase';
  assert.deepEqual(stuck(cards), ['eden:card_table: deal sets phase, and nothing takes it back as the last player leaves']);
  assert.deepEqual(all.flatMap(stuck), []);
});

test('#9535 the panels keep the field their stage was, told to the creator alone and set by nothing', () => {
  for (const kind of ['eden:panel_table', 'eden:hall_panel']) {
    const e = all.find((x) => x.kind === kind);
    // Taken out, it holds the whole entry back in every world that has the kind (`entries.state-removed`).
    assert.deepEqual([e.state.phase?.n, e.state.phase?.audience], [28, {rule: 'creator'}], kind);
    assert.deepEqual(Object.values(e.forms).flatMap((f) => changes(f, 'set')).filter((x) => x.field === 'phase'), [], kind);
  }
});

test('#9938 the card table keeps its phase, told to the creator alone, and no act asks for it', () => {
  const e = all.find((x) => x.kind === 'eden:card_table');
  assert.deepEqual([e.state.phase?.n, e.state.phase?.audience], [29, {rule: 'creator'}]);
  assert.deepEqual(Object.values(e.forms).flatMap((f) => f.needs ?? []).filter((n) => n.field === 'phase'), []);
  // An older release asks for it: a round dealt here is read there as it is.
  assert.deepEqual(['deal', 'take_the_pile'].map((f) => changes(e.forms[f], 'set').find((x) => x.field === 'phase')?.to), ['playing', 'over']);
});
