// #9535: the stage a thing tells (`roles.now.stage`) goes back when those who began it have left. Nothing in a form says
// "the last one", so a stage that joining sets is taken back by a leave of a role one holds at a time. A role several
// hold has no such leave: who is there and who has the floor is told by the links.
import test from 'node:test';
import assert from 'node:assert/strict';
import {readdirSync, readFileSync} from 'node:fs';

const KINDS = new URL('../../content/kinds/', import.meta.url);
const all = readdirSync(KINDS, {recursive: true}).filter((f) => f.endsWith('.json'))
  .map((f) => JSON.parse(readFileSync(new URL(f, KINDS), 'utf8'))).filter((e) => e?.forms);

const changes = (f, change) => (f.effects ?? []).filter((e) => e.change === change);

/** What is wrong with the stage `entry` tells, one line for each role whose joining sets it with no leave to take it back. */
function stuck(entry) {
  const stage = entry.roles?.now?.stage, forms = Object.entries(entry.forms), out = [];
  if (!stage) return out;
  const sets = (f) => changes(f, 'set').filter((e) => e.field === stage).map((e) => e.to);
  for (const role of Object.keys(entry.roles).filter((r) => r !== 'now')) {
    const joins = forms.filter(([, f]) => f.who === 'anyone' && changes(f, 'link').some((e) => e.link === role && e.from === 'actor') && sets(f).length);
    if (!joins.length) continue;
    const begun = joins.flatMap(([, f]) => sets(f));
    const leaves = forms.filter(([, f]) => f.who?.link === role && changes(f, 'unlink').some((e) => e.link === role && e.from === 'actor'));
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
