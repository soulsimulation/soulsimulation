// Tests for the entry format (Soul Actions SA-F1, #2842). Each test is one acceptance item of the issue.
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync, readdirSync} from 'node:fs';
import {fileURLToPath} from 'node:url';
import * as F from './format.mjs';

const root = fileURLToPath(new URL('../../', import.meta.url));
const read = p => readFileSync(root + p, 'utf8');
const ENTRIES = ['content/kinds/kitchen/kettle.json', 'content/kinds/seating/bench.json', 'content/kinds/gathering/lecture.json'];
const load = p => { const {entry, errors} = F.parseEntry(read(p)); assert.deepEqual(errors, []); return entry; };
const copy = v => structuredClone(v);
const refused = (entry, path, word) => {
  const errors = F.validateEntry(entry);
  assert.ok(errors.some(e => e.path === path && (!word || e.reason.includes(word))), `expected a refusal at ${path}${word ? ` (${word})` : ''}, got ${JSON.stringify(errors)}`);
};

test('A1: the kettle, the bench and the lecture validate; three malformed entries are refused naming the field', () => {
  const [kettle, bench, lecture] = ENTRIES.map(load);
  for (const e of [kettle, bench, lecture]) assert.deepEqual(F.validateEntry(e), [], e.kind);
  const hashes = F.hashKinds([kettle, bench, lecture, load('content/kinds/kitchen/sink.json'), load('content/kinds/kitchen/cup.json')]);
  for (const e of [kettle, bench, lecture]) assert.match(hashes.get(e.kind).ref, /^eden:[a-z]+@prov-1220[0-9a-f]{64}$/);

  const a = copy(kettle); a.state.water.default = 'lukewarm';
  refused(a, 'state.water.default');
  const b = copy(bench); b.forms.sit.steps[0] = {step: 'teleport', to: 'left'};
  refused(b, 'forms.sit.steps.0.step', 'closed list');
  const c = copy(lecture); c.forms.begin.effects[1].field = 'title';
  refused(c, 'forms.begin.effects.1.field');
});

test('A2: a float, a duration in ticks, a field without a number or an audience, and a Soul id in a field are refused', () => {
  const kettle = load(ENTRIES[0]);
  // A float, as written in the file (1.0 is a float literal even though JSON.parse reads it as 1) and as a value.
  const text = read(ENTRIES[0]).replace('"at_mm": [-135, 150, 0]', '"at_mm": [-135, 150.0, 0]');
  assert.ok(F.parseEntry(text).errors.some(e => e.reason.includes('floating-point')));
  const f = copy(kettle); f.points.grip.at_mm = [-135, 0.15, 0];
  refused(f, 'points.grip.at_mm.1', 'floating-point');
  // A duration in ticks, as a key and as a unit.
  const t = copy(kettle); t.forms.switch_on.effects[1] = {change: 'timer', form: 'boiled', after_ticks: 3000, event: 'boil_started'};
  refused(t, 'forms.switch_on.effects.1.after_ticks', 'ticks');
  const u = copy(kettle); u.state.heat = {n: 3, type: 'int', unit: 'mC/tick', default: 0, audience: 'public'};
  refused(u, 'state.heat.unit', 'ticks');
  // A field without a number, and one without an audience.
  const n = copy(kettle); delete n.state.water.n;
  refused(n, 'state.water.n', 'number');
  const au = copy(kettle); delete au.state.heating.audience;
  refused(au, 'state.heating.audience', 'who may see it');
  // A Soul's id inside a field: as a field that holds an id, and as a value.
  const s = copy(kettle); s.state.filled_by = {n: 3, type: 'soul', default: null, audience: 'public'};
  refused(s, 'state.filled_by.type', 'link');
  const v = copy(kettle); v.state.water = {...v.state.water, values: ['empty', 's_maya'], default: 's_maya'};
  refused(v, 'state.water.default', 'link');
});

test('#6372: a timer effect may keep a pending timer with keep_pending: true, and nothing else', () => {
  const planter = load('content/kinds/garden/planter.json');
  assert.deepEqual(F.validateEntry(planter), []);
  const i = planter.forms.water.effects.findIndex(e => e.change === 'timer');
  for (const bad of [false, 1, 'yes']) {
    const e = copy(planter); e.forms.water.effects[i].keep_pending = bad;
    refused(e, `forms.water.effects.${i}.keep_pending`, 'true');
  }
});

test('#6485: a link may go to the next holder of a role ({"next": <role>}), from the same end as the link', () => {
  const table = load('content/kinds/games/card_table.json');
  assert.deepEqual(F.validateEntry(table), []);
  const i = table.forms.play_card.effects.findIndex(e => e.change === 'link' && e.link === 'turn');
  const p = `forms.play_card.effects.${i}.from`;
  const e1 = copy(table); e1.forms.play_card.effects[i].from = {next: 'nobody'}; refused(e1, `${p}.next`, 'role');
  const e2 = copy(table); e2.forms.play_card.effects[i].from = {next: 'now'}; refused(e2, `${p}.next`, 'role');
  const e3 = copy(table); e3.forms.play_card.effects[i].from = {next: 'player', after: 1}; refused(e3, `${p}.after`, '');
  const e4 = copy(table); e4.links.turn.from = 'body'; refused(e4, `${p}.next`, 'same end');
  const e5 = copy(table); e5.forms.play_card.effects[i - 1].from = {next: 'player'}; refused(e5, `forms.play_card.effects.${i - 1}.from`, 'actor');
});

test('#6485: an unlink of the actor\'s may pass its link on ({"to": {"next": <role>}}): a turn handed on as its holder leaves', () => {
  const table = load('content/kinds/games/card_table.json');
  const i = table.forms.leave.effects.findIndex(e => e.to);
  assert.deepEqual(table.forms.leave.effects[i].to, {next: 'player'});
  const p = `forms.leave.effects.${i}`;
  const e1 = copy(table); e1.forms.leave.effects[i].to = {next: 'nobody'}; refused(e1, `${p}.to.next`, 'role');
  const e2 = copy(table); e2.forms.leave.effects[i].to = 'player'; refused(e2, `${p}.to`, 'next');
  const e3 = copy(table); e3.forms.leave.effects[i].from = 'all'; refused(e3, `${p}.from`, 'actor');
  const e4 = copy(table); e4.links.turn.from = 'body'; refused(e4, `${p}.to.next`, 'same end');
  const j = table.forms.play_card.effects.findIndex(e => e.change === 'link' && e.link === 'turn');
  const e5 = copy(table); e5.forms.play_card.effects[j].to = {next: 'player'}; refused(e5, `forms.play_card.effects.${j}.to`, '');
});

test('#8854: a transfer may come out of what the actor holds of a kind ({"held": <kind>}), into this thing', () => {
  const table = load('content/kinds/games/card_table.json');
  const i = table.forms.leave.effects.findIndex(e => e.change === 'transfer');
  assert.deepEqual(table.forms.leave.effects[i].from, {held: 'eden:table_hand'});
  const p = `forms.leave.effects.${i}`, with_ = (to) => { const e = copy(table); Object.assign(e.forms.leave.effects[i], to); return e; };
  refused(with_({from: {held: 'table hand'}}), `${p}.from.held`, 'a kind');
  refused(with_({from: {held: 'eden:table_hand', most: 1}}), `${p}.from.most`, '');
  refused(with_({into_field: 'pile'}), `${p}.into`, 'same field');
  refused(with_({amount: 0}), `${p}.amount`, 'above zero');
  // #8880: room and enough count what is held as the transfer moves it; after_moves does not
  for (const need of ['room', 'enough']) {
    const counts = copy(table); counts.forms.leave.needs = [{need}];
    assert.deepEqual(F.validateEntry(counts).filter(e => e.path === `${p}.from`), [], need);
  }
  const counted = copy(table); counted.forms.leave.needs = [{need: 'sum', fields: ['cards', 'pile'], at_most: 56, after_moves: true}]; refused(counted, `${p}.from`, 'does not count');
  // a form that is no leave says it needs one held, so that holding none is refused in words
  const give = copy(table);
  give.forms.give_back = {who: {link: 'player'}, starts: 'act', needs: [], steps: [], effects: [{change: 'transfer', field: 'cards', from: {held: 'eden:table_hand'}, into: 'this', amount: 1, event: 'gave_a_card_back'}]};
  refused(give, 'forms.give_back.effects.0.from', '"need": "hand"');
  give.forms.give_back.needs = [{need: 'hand', holds: 'eden:table_hand'}];
  assert.deepEqual(F.validateEntry(give), []);
});

test('#7028: a pass on (unlink with to: {next: <role>}) after the role\'s own unlink is refused: it would find no next holder', () => {
  for (const path of ['content/kinds/games/card_table.json', 'packages/form-rules/cases/kinds/test/story_circle.json']) {
    const entry = load(path);
    assert.deepEqual(F.validateEntry(entry), [], path);
    const fx = entry.forms.leave.effects;
    const i = fx.findIndex(e => e.to);
    const j = fx.findIndex(e => e.change === 'unlink' && e.link === fx[i].to.next);
    assert.ok(i >= 0 && j > i, `${path}: the pass comes before the role's own unlink`);
    const swapped = copy(entry);
    const s = swapped.forms.leave.effects;
    [s[i], s[j]] = [s[j], s[i]];
    refused(swapped, `forms.leave.effects.${j}.to.next`, 'pass-after-role-unlink');
  }
});

test('A3: reordering a file\'s keys does not change the hash; changing a form does', () => {
  const kettle = load(ENTRIES[0]);
  const reverse = v => Array.isArray(v) ? v.map(reverse) : v && typeof v === 'object' ? Object.fromEntries(Object.entries(v).reverse().map(([k, x]) => [k, reverse(x)])) : v;
  const reordered = reverse(kettle);
  assert.notEqual(JSON.stringify(reordered), JSON.stringify(kettle));
  const hash = e => F.hashKinds([e, load('content/kinds/kitchen/sink.json'), load('content/kinds/kitchen/cup.json')]).get('eden:kettle');
  assert.equal(hash(reordered).hash, hash(kettle).hash);
  assert.equal(hash(reordered).beside, hash(kettle).beside);

  const changed = copy(kettle); changed.forms.switch_on.effects[1].after_us = 120000000;
  assert.notEqual(hash(changed).hash, hash(kettle).hash);
  // Looks sit beside the kind: a better picture changes the beside hash, never the kind's name.
  const looks = copy(kettle); looks.looks.model = 'look:kettle_copper';
  assert.equal(hash(looks).hash, hash(kettle).hash);
  assert.notEqual(hash(looks).beside, hash(kettle).beside);
});

// The old engine's Soul catalog names (its verbs, place verbs and contract tag), fixed: that engine is leaving and its
// catalog no longer changes.
const OLD_CATALOG_NAMES = ['bow', 'cheer', 'clap', 'dance', 'east', 'gather', 'hang-out', 'jog', 'jump', 'jumping-jacks', 'lie',
  'nap', 'nod', 'point', 'pushups', 'rest', 'run', 'shake-head', 'sit-ground', 'situps', 'soul-catalog/1', 'stand', 'stretch',
  'stroll', 'walk', 'walk-to', 'wander', 'wave', 'yoga'];

// Today's engine's own names, read from its sources so that the list cannot fall behind them.
function todaysNames() {
  const schemas = read('packages/world-compiler/src/schemas.ts');
  const block = (src, start) => { const i = src.indexOf(start); assert.ok(i >= 0, start); return src.slice(i, src.indexOf('\n});', i)); };
  const names = new Set();
  for (const m of block(schemas, 'export const defSchema').matchAll(/^ {2}([a-zA-Z]+):/gm)) names.add(m[1]);
  for (const m of block(schemas, 'export const componentsSchema').matchAll(/^ {2}([a-zA-Z]+):/gm)) names.add(m[1]);
  for (const m of block(schemas, 'export const actionSchema').matchAll(/^ {2}([a-zA-Z]+):|op: z\.literal\('([a-z]+)'\)/gm)) names.add(m[1] ?? m[2]);
  for (const n of OLD_CATALOG_NAMES) names.add(n);
  names.add(/DEF_SCHEMA = '([^']+)'/.exec(schemas)[1]);
  return names;
}

// Words today's engine also uses that Engine v2's own contracts and tasks name for the same idea. They stay, and each
// says where Engine v2 names it. Anything else shared with today's names fails this test.
const ENGINE_V2_WORDS = {
  state: 'K3 (#2667): a kind declares state', slots: 'T2 on #2635: a kind says what children it admits; SA-D3 (#2855)',
  anchor: 'E2 (#2709): a selector has an anchor', place: 'E21 (#2791): a form\'s owner may be a kind of place',
  set: 'T6 on #2635: set a field is a generic change', sit: 'F1 (#2766): a step is sit or rise; E3 (#2777)',
  lie: 'E3 (#2777): where a body can sit, lie, stand or lean', stand: 'E3 (#2777); F1 (#2766): the thing\'s stand point',
  point: 'K3 (#2667): points, named places', schedule: 'E7 (#2756) and SA-F16: schedules are data',
  form: 'K3 (#2667) and F1 (#2766): a form, what can be done with a kind', body: 'T9 on #2635: bodies and behaviour',
  size: 'SA-P4 (#2863): a part of `looks.shape` says its size in whole mm; here since its most is stated (#10471)',
  category: 'SA-C1 (#2865): a card names the category a search ranks a kind on',
  synonyms: 'SA-C1 (#2865): a card lists the other words a search finds a kind by',
  stairs: 'E12 (#2783) and SA-F14 (#2884): a spot a rider may not step onto is stairs, a door or a ladder',
  roles: 'B5 (#2724) and SA-G1a (#2872): an activity\'s roles, each a link type its members hold',
  name: 'SA-F13 (#2852): each outcome of a draw has a name, carried on its event',
  when: 'SA-F15 (#2853): what begins a reaction', light: 'E6 (#2755): the world announces its light, which a reaction may begin at (SA-F15)',
  floor: 'SA-G1b (#2873) and B5 (#2724): an activity\'s now line names the role whose members have the floor',
};

test('A4: no part of the format names a verb, file or field of today\'s engine', () => {
  const today = todaysNames();
  assert.ok(today.size > 60, `read ${today.size} of today's names`);
  // The format's whole vocabulary: every exported list and table, and every key the validator accepts.
  const words = new Set();
  const add = v => { if (typeof v === 'string') words.add(v); else if (Array.isArray(v)) v.forEach(add); else if (v && typeof v === 'object') for (const [k, x] of Object.entries(v)) { words.add(k); add(x); } };
  for (const [k, v] of Object.entries(F)) if (/^[A-Z_]+$/.test(k)) add(v);
  const src = read('tools/entry/format.mjs');
  for (const m of src.matchAll(/only\([^,]+, \[([^\]]*)\]/g)) for (const w of m[1].matchAll(/'([^']+)'/g)) words.add(w[1]);
  assert.ok(words.size > 80, `read ${words.size} words of the format`);
  const shared = [...words].filter(w => today.has(w) && !(w in ENGINE_V2_WORDS));
  assert.deepEqual(shared, [], 'the format names today\'s engine');
  // No file of today's engine, nor its schema tags, in the format, its page or the entries.
  for (const p of ['tools/entry/format.mjs', 'docs/soul-actions/entry-format.md', ...readdirSync(root + 'docs/soul-actions/entry').map(f => `docs/soul-actions/entry/${f}`), ...ENTRIES]) {
    const body = read(p).replace(/^\/\/.*$/gm, '');
    for (const pat of [/apps\/server\//, /packages\/(?:world-compiler|kernel|engine-|generators)/, /\bdef\/1\b/, /\bkit\/2\b/, /soul-catalog\/1/, /\bcore[-/][a-z]/, /\bew:/]) assert.doesNotMatch(body, pat, `${p} names today's engine`);
  }
});

test('A5: a form owned by the body\'s family and one owned by a kind of ground both validate', () => {
  const body = {format: F.FORMAT, kind: 'eden:humanoid', owner: 'family',
    forms: {bow: {who: 'anyone', starts: 'act', needs: [], steps: [{step: 'move', move: 'bow'}], effects: []}}};
  const sand = {format: F.FORMAT, kind: 'eden:sand', owner: 'place',
    forms: {build_sandcastle: {who: 'anyone', starts: 'act', needs: [],
      steps: [{step: 'move', move: 'dig'}, {step: 'wait', us: 20000000}],
      effects: [{change: 'create', kind: 'eden:sandcastle', into: 'here', event: 'sandcastle_built'}]}}};
  const castle = {format: F.FORMAT, kind: 'eden:sandcastle', owner: 'thing', geometry: {bounds_mm: [400, 300, 400]}, forms: {}};
  for (const e of [body, sand, castle]) assert.deepEqual(F.validateEntry(e), [], e.kind);
  // The ground's hash covers the kind it makes; kinds that refer to each other in a circle are refused by name.
  const before = F.hashKinds([body, sand, castle]).get('eden:sand').hash;
  const bigger = copy(castle); bigger.geometry.bounds_mm = [600, 300, 600];
  assert.notEqual(F.hashKinds([body, sand, bigger]).get('eden:sand').hash, before);
  const loop = copy(castle); loop.forms.crumble = {who: 'anyone', starts: 'act', needs: [], steps: [], effects: [{change: 'create', kind: 'eden:sand', into: 'here', event: 'crumbled'}]};
  assert.throws(() => F.hashKinds([sand, loop]), /circle: eden:sand -> eden:sandcastle -> eden:sand/);
});

test('E107: a kind says whether the ground under its slots is blocked, "boxed" (the default) or "open"; nothing else', () => {
  const stand = load('content/kinds/construction/frame_stand.json');
  assert.equal(stand.geometry.under, 'open');
  assert.deepEqual(F.validateEntry(stand), []);
  const bad = copy(stand); bad.geometry.under = 'never';
  refused(bad, 'geometry.under', 'open');
});

test('#11864: a kind says how far round its middle nobody goes down on the ground, 1 to 2500 whole mm', () => {
  const fire = load('content/kinds/camp/campfire.json');
  assert.equal(fire.geometry.clear_mm, 900);
  assert.deepEqual(F.validateEntry(fire), []);
  for (const clear_mm of [0, -1, 2501, 900.5, '900', null]) { const bad = copy(fire); bad.geometry.clear_mm = clear_mm; refused(bad, 'geometry.clear_mm', '2500'); }
});

const row0 = kinds => kinds.get('mars:deck_row_2');
test('E301.4: a place\'s joins, a join point\'s brace and brace_levels are accepted; bad joins are refused by name', () => {
  const kinds = new Map(F.loadDir(root + 'content/kinds').map(p => JSON.parse(readFileSync(p, 'utf8'))).map(e => [e.kind, e]));
  // every entry of the library, so a later plan with a bad join fails here, and a later kind that is hauled and runs a line
  for (const [k, e] of kinds) assert.deepEqual([...F.joinErrors(e, kinds), ...F.haulErrors(e, kinds)], [], k);
  for (const k of ['mars:rack_bay', 'mars:deck_bay', 'mars:deck_row_2', 'mars:deck_row_3', 'mars:shade_site', 'mars:rack_upright', 'mars:rack_upright_12ft', 'mars:timber_bent']) assert.deepEqual(F.validateEntry(kinds.get(k)), [], k);
  // a join is never passed unchecked: kinds it names that are not loaded are refused
  assert.ok(F.joinErrors(row0(kinds), new Map()).some(x => x.path === 'slots.beam_1_low_l.joins.0' && x.reason.includes('none of them loaded')));
  const row = kinds.get('mars:deck_row_2');
  const joinRefused = (edit, path, word) => {
    const e = copy(row); edit(e.slots);
    const errors = [...F.validateEntry(e), ...F.joinErrors(e, kinds)];
    assert.ok(errors.some(x => x.path === path && x.reason.includes(word)), `expected ${path} (${word}), got ${JSON.stringify(errors)}`);
  };
  // a `to` that is no place of the plan
  joinRefused(s => { s.beam_1_low_l.joins[0].to = 'frame_9'; }, 'slots.beam_1_low_l.joins.0.to', 'no other place');
  // an `own` or `its` that is no joint point of a kind the place admits
  joinRefused(s => { s.beam_1_low_l.joins[0].own = 'grip_mid'; }, 'slots.beam_1_low_l.joins.0.own', 'no joint point');
  joinRefused(s => { s.beam_1_low_l.joins[0].its = 'seat_front_l_7'; }, 'slots.beam_1_low_l.joins.0.its', 'no joint point');
  // connectors that do not mate: a joist's end is a beam seat, as a frame's is
  joinRefused(s => { s.joist_1_1.joins[0] = {to: 'frame_1', own: 'end_l', its: 'seat_front_l_0'}; }, 'slots.joist_1_1.joins.0', 'do not mate');
  // a join toward a kind with braces that names no `its`, or one whose point names no brace
  joinRefused(s => { delete s.beam_2_high_r.joins[1].its; }, 'slots.beam_2_high_r.joins.1.its', 'names braces');
  const bent = copy(kinds.get('mars:timber_bent'));
  delete bent.points.seat_back_l.brace;
  const site = kinds.get('mars:shade_site'), braced = new Map([...kinds, ['mars:timber_bent', bent]]);
  assert.ok(F.joinErrors(site, braced).some(x => x.path === 'slots.rail_l.joins.1.its' && x.reason.includes('names no brace')));
  // a `brace` on a point that is no joint, and a brace_levels below 1
  const frame = copy(kinds.get('mars:rack_upright_12ft'));
  frame.points.grip_low.brace = 'left';
  refused(frame, 'points.grip_low.brace', 'joint point only');
  const flat = copy(kinds.get('mars:rack_upright_12ft')); flat.state.brace_levels.default = 0;
  refused(flat, 'state.brace_levels', 'from 1');
});

test('#9133: a kind held standing that is raised names both its foot and how many raise it', () => {
  const kinds = new Map(F.loadDir(root + 'content/kinds').map(p => JSON.parse(readFileSync(p, 'utf8'))).map(e => [e.kind, e]));
  const standing = [...kinds.values()].filter(e => e.state?.hold_crew !== undefined && e.links === undefined).map(e => e.kind).sort();
  assert.deepEqual(standing, ['mars:rack_upright', 'mars:rack_upright_12ft', 'mars:rack_upright_6m', 'mars:timber_bent'], 'held standing');
  for (const k of standing) assert.deepEqual(F.validateEntry(kinds.get(k)), [], k);
  // the timber bent says neither yet (#9172): it is put and carried standing, and passes
  assert.equal(kinds.get('mars:timber_bent').points.foot, undefined);
  assert.equal(kinds.get('mars:timber_bent').state.raise_crew, undefined);
  // a part a plan joins to it (the timber rail: it declares its joining link) is not held standing
  assert.deepEqual(F.validateEntry(kinds.get('mars:timber_rail')), []);
  const footless = copy(kinds.get('mars:rack_upright_12ft')); delete footless.points.foot;
  refused(footless, 'points.foot', 'names its foot');
  const crewless = copy(kinds.get('mars:rack_upright_6m')); delete crewless.state.raise_crew;
  refused(crewless, 'state.raise_crew', 'how many raise');
  const one = copy(kinds.get('mars:rack_upright_12ft')); one.state.raise_crew.default = 1;
  refused(one, 'state.raise_crew', '2 or more');
});

test('#6092: the now line\'s floor names a role or a link of the kind; anything else is refused', () => {
  const panel = load('content/kinds/hall/panel.json');
  assert.equal(panel.roles.now.floor, 'floor');
  assert.ok(!('floor' in panel.roles) && panel.links.floor, 'the panel\'s floor is a link, not a role');
  assert.deepEqual(F.validateEntry(panel), []);
  const byRole = copy(panel); byRole.roles.now.floor = 'speaker';
  assert.deepEqual(F.validateEntry(byRole), []);
  for (const floor of ['nobody', 'now', 'phase']) {
    const bad = copy(panel); bad.roles.now.floor = floor;
    refused(bad, 'roles.now.floor', 'a role or a link');
  }
});

test('#8648: the now line\'s floor may go with a held thing: a link of most 1 from a thing; anything else is refused', () => {
  const stand = load('content/kinds/conference/conference_question.json'), toast = load('content/kinds/celebration/toast.json');
  for (const e of [stand, toast]) {
    assert.deepEqual(e.roles.now.floor, {held: 'mic'}, e.kind);
    assert.deepEqual(F.validateEntry(e), [], e.kind);
  }
  const with_ = (floor, link = {}) => { const e = copy(stand); e.roles.now.floor = floor; Object.assign(e.links.mic, link); return e; };
  const why = '{"held": "<link>"}, a link of most 1 from a thing';
  refused(with_({held: 'mic'}, {most: 2}), 'roles.now.floor', why);
  refused(with_({held: 'mic'}, {from: 'body'}), 'roles.now.floor', why);
  const open = with_({held: 'mic'}); delete open.links.mic.most;
  refused(open, 'roles.now.floor', why);
  for (const floor of [{held: 'nothing'}, {held: 1}, {}, {held: 'mic', or: 'asker'}, ['microphone'], null]) refused(with_(floor), 'roles.now.floor', why);
});

test('grip hand offsets accept the native centered millimetre vectors and omission', () => {
  const entry = load(ENTRIES[0]);
  for (const pair of [undefined, [[-100, 0, 0], [100, 0, 0]], [[1, -2, 3], [-1, 2, -3]], [[0, 0, 0], [0, 0, 0]], [[F.OWN_LENGTH_MOST_MM, 0, 0], [-F.OWN_LENGTH_MOST_MM, 0, 0]]]) {
    if (pair === undefined) delete entry.points.grip.hand_offsets_mm;
    else entry.points.grip.hand_offsets_mm = pair;
    assert.deepEqual(F.validateEntry(entry), []);
  }
});

test('grip hand offsets refuse malformed, noninteger, uncentered and overflowing pairs', () => {
  const entry = load(ENTRIES[0]);
  for (const pair of [null, {}, [], [[0, 0, 0]], [[0, 0, 0], [0, 0, 0], [0, 0, 0]], [[0, 0], [0, 0, 0]], [[0, 0, 0, 0], [0, 0, 0]], [[0.5, 0, 0], [-0.5, 0, 0]], [['1', 0, 0], [-1, 0, 0]], [[true, 0, 0], [-1, 0, 0]], [[1, 0, 0], [0, 0, 0]], [[9_223_372_036_854_776, 0, 0], [-9_223_372_036_854_776, 0, 0]]]) {
    entry.points.grip.hand_offsets_mm = pair;
    refused(entry, 'points.grip.hand_offsets_mm', 'two centered');
  }
  entry.points.grip.hand_offsets_mm = [[-100, 0, 0], [100, 0, 0]];
  entry.points.over = {...entry.points.grip, role: 'hand_over'};
  assert.deepEqual(F.validateEntry(entry), []);
  entry.points.grip.role = 'contact';
  refused(entry, 'points.grip.hand_offsets_mm', 'grip or hand_over only');
});

test('#6929: a form may say it ends its activity (`ends`, the words of why, by key); a wrong key or a kind with no roles is refused', () => {
  const floor = load('content/kinds/together/dance_floor.json');
  assert.equal(floor.forms.stop_the_music.ends, 'the_music_stopped');
  assert.ok(floor.text.the_music_stopped);
  const unknown = copy(floor); unknown.forms.stop_the_music.ends = 'quiet';
  refused(unknown, 'forms.stop_the_music.ends', 'text table');
  const kettle = load('content/kinds/kitchen/kettle.json'), form = Object.keys(kettle.forms)[0];
  const lone = copy(kettle); lone.forms[form].ends = 'card'; lone.text.card ??= 'A kettle.';
  refused(lone, `forms.${form}.ends`, 'roles are its links');
});

test('an act may be walked from either end only when it is two walks to two ends (#11808)', () => {
  const bridge = JSON.parse(readFileSync(new URL('../../content/kinds/places/bridge.json', import.meta.url), 'utf8'));
  assert.equal(bridge.forms.cross.either_way, true);
  assert.deepEqual(F.validateEntry(bridge), []);
  for (const change of [(f) => { f.either_way = 'yes'; }, (f) => { f.steps.pop(); }, (f) => { f.steps[1].point = f.steps[0].point; }, (f) => { f.steps.splice(1, 0, {step: 'wait', us: 1000000}); }]) {
    const e = copy(bridge); change(e.forms.cross);
    refused(e, 'forms.cross.either_way', '');
  }
});

test('souls#7921: a role may say its `turn`, a field and its value or an enum field whose values name the role; a wrong shape is refused by name', () => {
  const chess = load('content/kinds/games/chess_table.json'), checkers = load('content/kinds/games/checkers_table.json');
  assert.deepEqual(chess.roles.white.turn, {field: 'turn'});
  assert.deepEqual(checkers.roles.light.turn, {field: 'turn', is: 'light'});
  for (const e of [chess, checkers]) assert.deepEqual(F.validateEntry(e), [], e.kind);
  const bool = copy(checkers); bool.state.lit = {n: 40, type: 'bool', default: false, audience: {rule: 'everyone'}}; bool.roles.dark.turn = {field: 'lit', is: true};
  assert.deepEqual(F.validateEntry(bool), []);

  const word = copy(chess); word.roles.white.turn = 'turn';
  refused(word, 'roles.white.turn', 'an object');
  const lacks = copy(chess); lacks.roles.white.turn = {field: 'side'};
  refused(lacks, 'roles.white.turn.field', 'a state field of this kind');
  const notValue = copy(checkers); notValue.roles.dark.turn.is = 'red';
  refused(notValue, 'roles.dark.turn.is', 'a value of field "turn"');
  const unnamed = copy(chess); unnamed.roles.white.turn = {field: 'phase'};
  refused(unnamed, 'roles.white.turn.is', 'one of whose values is "white"');
  const extra = copy(checkers); extra.roles.dark.turn.when = 'now';
  refused(extra, 'roles.dark.turn.when', 'unknown key');
});

test('souls#7922: a role may say which of the kind\'s other roles it `leads`; anything else is refused by name', () => {
  const floor = load('content/kinds/together/dance_floor.json'), band = load('content/kinds/music/band.json'), lecture = load('content/kinds/hall/lecture.json');
  assert.deepEqual(floor.roles.dj.leads, ['dancer']);
  assert.deepEqual(band.roles.leader.leads, ['player', 'seated_player', 'listener']);
  assert.deepEqual(lecture.roles.speaker.leads, ['listener']);
  for (const e of [floor, band, lecture]) assert.deepEqual(F.validateEntry(e), [], e.kind);

  const word = copy(floor); word.roles.dj.leads = 'dancer';
  refused(word, 'roles.dj.leads', 'never empty');
  const none = copy(floor); none.roles.dj.leads = [];
  refused(none, 'roles.dj.leads', 'never empty');
  const self = copy(floor); self.roles.dj.leads = ['dj'];
  refused(self, 'roles.dj.leads.0', 'another role of this kind');
  const now = copy(lecture); now.roles.speaker.leads = ['now'];
  refused(now, 'roles.speaker.leads.0', 'another role of this kind');
  const unknown = copy(band); unknown.roles.leader.leads = ['drummer'];
  refused(unknown, 'roles.leader.leads.0', 'another role of this kind');
  const twice = copy(band); twice.roles.leader.leads = ['player', 'player'];
  refused(twice, 'roles.leader.leads.1', 'once');
});

test('#6592: a role may say `open` and `part`; a wrong shape of either is refused by name', () => {
  const floor = load('content/kinds/together/dance_floor.json'), chess = load('content/kinds/games/chess_table.json');
  assert.deepEqual(floor.roles.dancer.part, {act: 'dance', while: {field: 'playing', is: true}, on_beat: true});
  assert.equal(chess.roles.white.open, true);
  for (const e of [floor, chess]) assert.deepEqual(F.validateEntry(e), [], e.kind);
  const closed = copy(chess); closed.roles.black.open = false;
  assert.deepEqual(F.validateEntry(closed), []);
  const bare = copy(floor); bare.roles.dancer.part = {act: 'clap'};
  assert.deepEqual(F.validateEntry(bare), [], 'while and on_beat are optional');

  const yes = copy(chess); yes.roles.white.open = 'yes';
  refused(yes, 'roles.white.open', 'true or false');
  const extra = copy(floor); extra.roles.dancer.part.target = 'at_the_deck';
  refused(extra, 'roles.dancer.part.target', 'unknown key');
  const lacks = copy(floor); lacks.roles.dancer.part.while.field = 'volume';
  refused(lacks, 'roles.dancer.part.while.field', 'a state field of this kind');
  const notValue = copy(floor); notValue.roles.dancer.part.while.is = 'loud';
  refused(notValue, 'roles.dancer.part.while.is', 'a value of field "playing"');
  const offBeat = copy(floor); offBeat.roles.dancer.part.on_beat = false;
  refused(offBeat, 'roles.dancer.part.on_beat', 'true, or left out');
  const unknown = copy(chess); unknown.roles.white.opens = true;
  refused(unknown, 'roles.white.opens', 'unknown key');
});

test('#5434: a role may say `crew: false`; the carry\'s stay is apart from its crew', () => {
  const carry = JSON.parse(readFileSync(new URL('../../content/kinds/construction/carry.json', import.meta.url), 'utf8'));
  assert.equal(carry.roles.stay.crew, false);
  assert.equal(carry.links.stay.most, 4);
  for (const r of ['front', 'back', 'side']) assert.equal(carry.roles[r].crew, undefined, r);
});

test('#6373: a role may say `least` (zero or more) and `turns: false`; the carry\'s roles do not turn', () => {
  const carry = load('content/kinds/construction/carry.json');
  for (const r of ['front', 'back', 'side']) assert.equal(carry.roles[r].turns, false, r);
  assert.deepEqual(F.validateEntry(carry), []);
  const two = copy(carry); two.roles.side.least = 2;
  assert.deepEqual(F.validateEntry(two), []);
  const none = copy(carry); none.roles.front.least = 0; none.roles.front.turns = undefined;
  assert.deepEqual(F.validateEntry(none), []);
  const half = copy(carry); half.roles.side.least = 1.5;
  refused(half, 'roles.side.least', 'a whole number');
  const below = copy(carry); below.roles.side.least = -1;
  refused(below, 'roles.side.least', 'a whole number');
  const over = copy(carry); over.roles.front.least = 2;
  refused(over, 'roles.front.least', 'at most the role\'s places');
  const yes = copy(carry); yes.roles.side.turns = true;
  refused(yes, 'roles.side.turns', 'false, or left out');
});

test('#7615: a how-to step may give its act\'s counts and choices; anything else is refused at its path', () => {
  const chess = JSON.parse(readFileSync(root + 'content/kinds/games/chess_table.json', 'utf8'));
  assert.deepEqual(F.validateEntry(chess), []);
  const bad = (args) => {
    const e = structuredClone(chess);
    e.howtos.play.steps[3].args = args;
    return F.validateEntry(e).map((x) => x.path);
  };
  assert.deepEqual(bad({ from: 12, to: 28, promotion: 0 }), []);
  assert.deepEqual(bad({ from: -1, to: 28, promotion: 0 }), ['howtos.play.steps.3.args.from']);
  assert.deepEqual(bad({ square: 3 }), ['howtos.play.steps.3.args.square']);
  assert.deepEqual(bad([12]), ['howtos.play.steps.3.args']);
});

test('#10154: an argument may state the value it has when the act leaves it out, of its own type', () => {
  const kind = (path) => JSON.parse(readFileSync(root + 'content/kinds/' + path, 'utf8'));
  const chess = kind('games/chess_table.json'), spindle = kind('fibre/hand_spindle.json');
  for (const f of ['move_white', 'move_black']) assert.deepEqual(chess.forms[f].takes, { from: { type: 'count' }, to: { type: 'count' }, promotion: { type: 'count', default: 0 } });
  for (const f of ['spin_soft', 'spin_firm', 'spin_hard', 'unspin']) assert.deepEqual(spindle.forms[f].takes, { amount: { type: 'count', default: 1 } });
  assert.deepEqual(F.validateEntry(spindle), []);
  const at = (take, starts = 'act') => {
    const e = structuredClone(chess);
    e.forms.move_white.takes.promotion = take;
    e.forms.move_white.starts = starts;
    return [...new Set(F.validateEntry(e).map((x) => x.path))].filter((p) => p.startsWith('forms.move_white.takes'));
  };
  const D = 'forms.move_white.takes.promotion.default';
  assert.deepEqual(at({ type: 'count', default: 5 }), []);
  assert.deepEqual(at({ type: 'duration', default: 0 }), []);
  for (const v of ['0', -1, 1.5, true, null, [0], 2 ** 53]) for (const type of ['count', 'duration']) assert.deepEqual(at({ type, default: v }), [D], `${type} ${JSON.stringify(v)}`);
  assert.deepEqual(at({ type: 'value', of: ['queen', 'rook'], default: 'queen' }), []);
  for (const v of ['king', 0, null]) assert.deepEqual(at({ type: 'value', of: ['queen', 'rook'], default: v }), [D], `value ${JSON.stringify(v)}`);
  for (const type of ['thing', 'slot', 'text', 'part', 'placement']) assert.deepEqual(at({ type, default: 0 }), [D], `${type}: no value to state`);
  assert.deepEqual(at({ type: 'count', default: 0 }, 'timer'), [D], 'no Soul leaves out the argument of a timer\'s form');
  // #11272: a thing left out is who acts, and only that; its selector may stand beside it
  const select = { of: 'things', in: 'here', anchor: 'me', order: 'nearest', rank: 1 };
  for (const take of [{ type: 'thing', default: 'me' }, { type: 'thing', default: 'me', select }]) assert.deepEqual(at(take), []);
  for (const v of ['this', 'chair', true]) assert.deepEqual(at({ type: 'thing', default: v }), [D], `thing ${v}`);
  assert.deepEqual(at({ type: 'thing', default: 'me' }, 'timer'), [D]);
});

test('#8300: a moving part turns as its looks draw it, and a point names a part it declares', () => {
  const door = JSON.parse(readFileSync(fileURLToPath(new URL('../../content/kinds/doors/door.json', import.meta.url)), 'utf8'));
  assert.deepEqual(F.validateEntry(door), []);
  const turned = copy(door); turned.geometry.parts.door.turn_mdeg.true = 90000;
  refused(turned, 'geometry.parts.door.turn_mdeg', 'the same way');
  const hinged = copy(door); hinged.geometry.parts.door.pivot_mm = [500, 0, 0];
  refused(hinged, 'geometry.parts.door.pivot_mm', 'same pivot');
  const tipped = copy(door); tipped.geometry.parts.door.axis = 'x';
  refused(tipped, 'geometry.parts.door.axis', 'vertical');
  const loose = copy(door); loose.points.handle.part = 'lid';
  refused(loose, 'points.handle.part', 'geometry.parts declares');
});

test('#8880: a hand need may ask that no hand holds a kind (holds_none), alone and naming a kind', () => {
  const table = load('content/kinds/games/card_table.json');
  assert.deepEqual(F.validateEntry(table), []);
  const p = 'forms.draw_a_hand.needs.0';
  const bad = (n, path, word) => { const t = copy(table); t.forms.draw_a_hand.needs[0] = n; refused(t, path, word); };
  bad({need: 'hand', holds_none: 'table hand'}, `${p}.holds_none`, 'a kind');
  bad({need: 'hand', holds_none: 'eden:table_hand', free: true}, p, 'exactly one');
});

test('#9006: where a load\'s crew stands sits beside its meaning: its hash keeps, and a malformed one is named', () => {
  const beam = load('content/kinds/construction/rack_beam.json'), frame = load('content/kinds/construction/rack_upright.json');
  for (const e of [beam, frame]) assert.deepEqual(F.validateEntry(e), [], e.kind);
  const bare = copy(beam); delete bare.crew;
  assert.equal(F.hashKinds([beam]).get(beam.kind).ref, F.hashKinds([bare]).get(beam.kind).ref, 'the same kind');
  const bad = (crew, path, word) => { const b = copy(beam); b.crew = crew; refused(b, path, word); };
  bad([], 'crew', 'an object');
  bad({}, 'crew', 'at least one');
  bad({stop_mm: 450}, 'crew.stop_mm', 'unknown key');
  bad({put_off_mm: 0}, 'crew.put_off_mm', 'from 1 to 1000000');
  // #9070: every number within a kind's bounds' limit, as the Rust check has it.
  bad({put_off_mm: 1000001}, 'crew.put_off_mm', 'from 1 to 1000000');
  bad({carry_mm: [[0, 0, -1000001], [0, 0, 760]]}, 'crew.carry_mm', 'from -1000000 to 1000000');
  bad({carry_mm: [[0, 0, 760]]}, 'crew.carry_mm', 'two different places');
  bad({hold_mm: [[0, 0, 500], [0, 0, 500]]}, 'crew.hold_mm', 'two different places');
});

test('#10175: a kind states 1 to 16 tops, each within its bounds but for 50 mm', () => {
  const table = tops => { const e = JSON.parse(readFileSync(fileURLToPath(new URL('../../content/kinds/furniture/table.json', import.meta.url)), 'utf8')); e.geometry.tops = tops; return F.validateEntry(e).map(f => f.path); };
  const row = {top_mm: 750, size_mm: [1170, 770], at_mm: [5, -5]};
  assert.deepEqual([table([row]), table(Array(16).fill(row))], [[], []]);
  assert.deepEqual([table([]), table(row), table(Array(17).fill(row))], [['geometry.tops'], ['geometry.tops'], ['geometry.tops']]);
  for (const past of [{top_mm: 800}, {size_mm: [1400, 770]}, {at_mm: [0, 100]}]) assert.deepEqual(table([row, {...row, ...past}]), ['geometry.tops.1']);
});

test('#11070: a thing laid along a line says how it is walked: a hump from bank to bank, or level over water', () => {
  const bridge = deck => { const e = JSON.parse(readFileSync(fileURLToPath(new URL('../../content/kinds/places/bridge.json', import.meta.url)), 'utf8')); e.geometry.deck = deck; return F.validateEntry(e).map(f => f.path); };
  for (const deck of [{width_mm: 3000}, {width_mm: 600, rise_mm: 0}, {width_mm: 2400, over_water_mm: 700, platform_mm: 5000}]) assert.deepEqual(bridge(deck), []);
  for (const [deck, path] of [[{}, 'geometry.deck.width_mm'], [[3000], 'geometry.deck'], [{width_mm: 599}, 'geometry.deck.width_mm'], [{width_mm: 3000, rise_mm: 10001}, 'geometry.deck.rise_mm'], [{width_mm: 3000, high: 1}, 'geometry.deck.high'],
    [{width_mm: 3000, rise_mm: 1400, over_water_mm: 700}, 'geometry.deck'], [{width_mm: 3000, platform_mm: 5000}, 'geometry.deck.platform_mm']]) assert.deepEqual(bridge(deck), [path]);
});

test('#11141: a thing laid along a line says how thick and how high it stands in the way', () => {
  const hedge = (border, more) => { const e = JSON.parse(readFileSync(fileURLToPath(new URL('../../content/kinds/plants/hedge.json', import.meta.url)), 'utf8')); Object.assign(e.geometry, {border}, more); return F.validateEntry(e).map(f => f.path); };
  for (const border of [{thick_mm: 800, high_mm: 1200}, {thick_mm: 50, high_mm: 50}]) assert.deepEqual(hedge(border), []);
  for (const [border, path] of [[{thick_mm: 800}, 'geometry.border.high_mm'], [[800], 'geometry.border'], [{thick_mm: 49, high_mm: 1200}, 'geometry.border.thick_mm'], [{thick_mm: 800, high_mm: 49}, 'geometry.border.high_mm'],
    [{thick_mm: 800, high_mm: 1200, wide_mm: 1}, 'geometry.border.wide_mm']]) assert.deepEqual(hedge(border), [path]);
  assert.deepEqual(hedge({thick_mm: 800, high_mm: 1200}, {deck: {width_mm: 3000}}), ['geometry.border']);
});

test('#11141: a gate is a doorway by itself, and names the state that says whether it is open', () => {
  const gate = (more, state) => { const e = JSON.parse(readFileSync(fileURLToPath(new URL('../../content/kinds/containers/garden_gate.json', import.meta.url)), 'utf8')); Object.assign(e.geometry, more); Object.assign(e.state.open, state); return F.validateEntry(e).map(f => f.path); };
  assert.deepEqual(gate(), []);
  for (const more of [{doorway: 'shut'}, {doorway: true}, {bounds_mm: [799, 1320, 160]}, {deck: {width_mm: 3000}}]) assert.ok(gate(more).includes('geometry.doorway'), JSON.stringify(more));
  assert.ok(gate({}, {default: true}).includes('geometry.doorway'));
});

test('#11564: boxes and floors that stand while a state has a value name that state and its values', () => {
  const box = [[0, 0, 100, 100, 0, 0, 500]], up = {field: 'open', is: ['false'], solids_mm: box}, down = {field: 'open', is: ['true'], floors: [{top_mm: 40, size_mm: [900, 900]}]};
  const lid = (rows, more = {}) => { const e = JSON.parse(readFileSync(fileURLToPath(new URL('../../content/kinds/containers/garden_gate.json', import.meta.url)), 'utf8')); delete e.geometry.doorway; Object.assign(e.geometry, {solids_mm: [], while: rows}, more); return F.validateEntry(e).map(f => f.path); };
  assert.deepEqual(lid([up, down]), []);
  assert.deepEqual(lid([up], {solids_mm: undefined}), ['geometry.solids_mm']);
  assert.deepEqual(lid([up], {doorway: 'open'}), ['geometry.while']);
  for (const [row, path] of [[{...up, field: 'shut'}, 'field'], [{...up, is: [false]}, 'is'], [{...up, is: ['maybe']}, 'is'], [{...up, solids_mm: []}, 'solids_mm'], [{...down, floors: [{top_mm: 40}]}, 'floors'], [{...up, tops: []}, 'tops']]) assert.deepEqual(lid([row]), [`geometry.while.0.${path}`]);
  assert.ok(lid([{field: 'open', is: ['true']}]).includes('geometry.while.0'));
  assert.ok(lid([{...up, solids_mm: Array(65).fill(box[0])}]).includes('geometry.solids_mm'));
});

test('#10434: every number of a kind lies within the range the world takes', () => {
  const rust = read('v2/crates/replica/src/kinds/defined.rs');
  const most = /pub const NUMBER_MOST: i128 = ([\d_]+);/.exec(rust)?.[1].replaceAll('_', '');
  assert.equal(most, String(Number.MAX_SAFE_INTEGER));
  const cabinet = load('content/kinds/play/arcade_cabinet.json');
  const form = Object.keys(cabinet.forms)[0], at = (cabinet.forms[form].needs ?? []).length;
  const asks = n => { const e = copy(cabinet); e.forms[form].needs = [...(e.forms[form].needs ?? []), {need: 'state', field: Object.keys(e.state)[0], at_least: n}]; return F.validateEntry(e).map(f => f.path).filter(p => p.endsWith('at_least')); };
  for (const n of [Number.MAX_SAFE_INTEGER, -Number.MAX_SAFE_INTEGER]) assert.deepEqual(asks(n), []);
  for (const n of [2 ** 53, -(2 ** 53)]) assert.ok(asks(n).includes(`forms.${form}.needs.${at}.at_least`));
});

test('#10440: a length, a speed, a wait and a time have a most each, the world\'s, and no shipped kind comes near one: ten times below, its bounds and where a ride goes twice', () => {
  const rust = read('v2/crates/replica/src/kinds/defined.rs');
  const has = (name, value) => assert.match(rust, new RegExp(`const ${name}: i128 = ${value};`));
  has('LENGTH_MOST_MM', '100_000_000'); has('SPEED_MOST_MM_S', '100_000'); has('TIME_MOST_US', '365 \\* DAY_S \\* 1_000_000'); has('DAY_S', '24 \\* 60 \\* 60'); has('OWN_LENGTH_MOST_MM', 'BOUNDS_MOST_MM as i128');
  assert.match(rust, /const BOUNDS_MOST_MM: i64 = 1_000_000;/); assert.equal(F.OWN_LENGTH_MOST_MM, 1_000_000);
  assert.deepEqual(JSON.parse(rust.match(/const OWN_SECTIONS: \[&str; \d+\] = (\[[^\]]*\]);/)[1]), F.OWN_SECTIONS);
  assert.deepEqual([F.LENGTH_MOST_MM, F.SPEED_MOST_MM_S, F.TIME_MOST_US, F.DAY_S], [100_000_000, 100_000, 365 * 86_400 * 1_000_000, 86_400]);
  // Which name has which range is one list, which the world's test reads too (each_number_has_the_range_the_entry_check_gives_it).
  const {numbers, own: sections} = JSON.parse(read('packages/form-rules/cases/words/numbers.json'));
  assert.ok(numbers.length > 20); assert.deepEqual(sections, F.OWN_SECTIONS);
  for (const {name, step = false, own, drawn, least, most, what} of numbers) { const part = own ? 'own' : drawn ? 'drawn' : 'other'; assert.deepEqual([F.leastOf(name, step, part), ...F.mostOf(name, step, part)], [least, most, what], name); }
  const hearth = load('content/kinds/camp/hearth.json');
  const over = change => { const e = copy(hearth); change(e); return F.validateEntry(e).filter(f => f.reason.includes('at most, from')).map(f => f.path); };
  const wait = e => Object.entries(e.forms).flatMap(([n, f]) => (f.steps ?? []).map((s, i) => [`forms.${n}.steps.${i}.us`, s])).find(([, s]) => s.step === 'wait');
  assert.deepEqual(over(() => {}), []);
  assert.deepEqual(over(e => { wait(e)[1].us = 86_400_000_001; }), [wait(hearth)[0]]);
  assert.deepEqual(over(e => { e.geometry.bounds_mm[0] = F.OWN_LENGTH_MOST_MM + 1; }), ['geometry.bounds_mm.0']);
  const list = name => JSON.parse(rust.match(new RegExp(`const ${name}: \\[&str; \\d+\\] = (\\[[^\\]]*\\]);`))[1].replace(/,\s*\]/, ']'));
  assert.deepEqual(list('DRAWN_LENGTHS'), F.DRAWN_LENGTHS); has('DRAWN_SCALE_MOST', '10_000');
  const page = read('apps/web/src/v2-engine/creator-kinds.ts').match(/SHAPE_LENGTH = new Set\((\[[^\]]*\])\)/)[1];
  assert.deepEqual(JSON.parse(page.replaceAll("'", '"')).filter(k => !F.DRAWN_LENGTHS.includes(k)), []);
  assert.deepEqual(over(e => { Object.assign(e.looks.shape.shapes[0], {size: [F.OWN_LENGTH_MOST_MM, 1, F.OWN_LENGTH_MOST_MM + 1], scale: [10_001, 1, 1]}); }), ['looks.shape.shapes.0.size.2', 'looks.shape.shapes.0.scale.0']);
  const chest = (far, own) => { const e = load('content/kinds/storage/chest.json'); e.links.looker.within_mm = far; e.points.stand.at_mm = [0, 0, -own]; return F.validateEntry(e).filter(f => f.reason.includes('at most, from')).map(f => f.path).sort(); };
  assert.deepEqual(chest(F.LENGTH_MOST_MM, F.OWN_LENGTH_MOST_MM), []);
  assert.deepEqual(chest(F.LENGTH_MOST_MM + 1, F.OWN_LENGTH_MOST_MM + 1), ['links.looker.within_mm', 'points.stand.at_mm.2']);
  // Where a ride stops and what it passes say how far the thing reaches in the world, not how large a thing on it is: as its bounds (#11661).
  const far = (f, e) => [...(e.ride?.stops ?? []).map(n => `${f}.points.${n}.at_mm`), `${f}.ride.way_mm`];
  let near = [], reaches = [];
  const walk = (v, key, step, at, part = 'whole') => {
    if (typeof v === 'number') { const [most] = F.mostOf(key, step, part); if (most < Number.MAX_SAFE_INTEGER && Math.abs(v) * (key === 'bounds_mm' || part === 'drawn' || reaches.some(p => at.startsWith(p)) ? 2 : 10) > most && key !== 'for_s') near.push(`${at} ${v}`); }
    else if (Array.isArray(v)) v.forEach((x, i) => walk(x, key, step, `${at}.${i}`, part));
    else if (v && typeof v === 'object') for (const [k, x] of Object.entries(v)) walk(x, k, 'step' in v, `${at}.${k}`, F.partOf(part, k));
  };
  const files = readdirSync(root + 'content/kinds', {recursive: true}).filter(f => f.endsWith('.json'));
  assert.ok(files.length > 400);
  const tight = (f, e) => { near = []; reaches = far(f, e); walk(e, '', false, f); return near; };
  assert.deepEqual(files.flatMap(f => tight(f, JSON.parse(read(`content/kinds/${f}`)))), []);
  const moved = change => { const e = load('content/kinds/rides/cable_car.json'); change(e); return tight('car', e); };
  assert.deepEqual(moved(e => { e.slots.red_cabin.at_mm[2] = -117_500; }), ['car.slots.red_cabin.at_mm.2 -117500'], 'a seat as far out is too far');
  assert.deepEqual(moved(e => { e.geometry.solids_mm[0][3] = 117_500; }), ['car.geometry.solids_mm.0.3 117500'], 'a part as large is too large');
});

test('#12300: a thing says how far under the surface of a water it lies, and no more', () => {
  const swan = load('content/kinds/scenery/swan.json');
  assert.deepEqual(F.validateEntry(swan), []); assert.equal(swan.in_water.under_mm, 145);
  for (const under_mm of [-1, 10001, 1.5, '9', null, undefined]) { const bad = copy(swan); bad.in_water = {under_mm}; refused(bad, 'in_water.under_mm', 'surface'); }
  const bad = copy(swan); bad.in_water.over_mm = 1; refused(bad, 'in_water.over_mm');
});
