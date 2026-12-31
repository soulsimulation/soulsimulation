// Tests for the check gate (Soul Actions SA-P2, #2862). Each test is one acceptance item of the issue.
import test from 'node:test';
import assert from 'node:assert/strict';
import {spawnSync} from 'node:child_process';
import {mkdtempSync, mkdirSync, readFileSync, writeFileSync, rmSync} from 'node:fs';
import {tmpdir} from 'node:os';
import {join} from 'node:path';
import {fileURLToPath} from 'node:url';
import * as C from './check.mjs';
import * as F from './format.mjs';

const root = fileURLToPath(new URL('../../', import.meta.url));
const CHECK = fileURLToPath(new URL('./check.mjs', import.meta.url));
const EXAMPLES = ['kitchen/kettle', 'seating/bench', 'gathering/lecture'].map(p => `${root}content/kinds/${p}.json`);
// One fixture per rule the data can break (`shape` is the format's own, tested in format.test.mjs).
const RULES = Object.keys(C.RULES).filter(r => r !== 'shape');
// The fixtures are the examples with one fault each, built here so they follow the examples as the format grows.
const ex = i => JSON.parse(readFileSync(EXAMPLES[i], 'utf8'));
const mk = (i, name, fn) => { const e = ex(i); e.kind = `fixture:${name.replace(/-/g, '_')}`; fn(e); return JSON.stringify(e, null, 2); };
const FIX = {
  exact: () => mk(0, 'exact', () => {}).replace(/"after_us": 150000000/, '"after_us": 1.5e8'),
  targets: () => mk(1, 'targets', e => { e.forms.sit.takes.seat.select.of = 'things'; }),
  makes: () => mk(0, 'makes', e => { e.forms.conjure = {who: 'anyone', starts: 'act', needs: [], steps: [], effects: [{change: 'create', kind: 'eden:bench', into: 'actor_hand', event: 'made'}]}; }),
  'engine-names': () => mk(0, 'engine-names', e => { e.state.server_flag = {...e.state.heating, n: 9}; }),
  'no-waiting': () => mk(0, 'no-waiting', e => { e.forms.boiled.effects.push({change: 'timer', form: 'boiled', after_us: 1000000, event: 'checked_again'}); }),
  bounded: () => mk(2, 'bounded', e => { delete e.links.listener.most; }),
  'way-out': () => mk(0, 'way-out', e => { e.forms.switch_on.needs.find(n => n.field === 'heating').is = true; }),
  moves: () => mk(0, 'moves', e => { delete e.motion; }),
  crew: () => mk(1, 'crew', e => { delete e.points.grip_left; }),
  card: () => mk(0, 'card', e => { delete e.card; }),
  'no-labels': () => mk(0, 'no-labels', e => { e.text.card = 'A cosy kettle for quiet afternoons.'; }),
  hatch: () => mk(0, 'hatch', e => { e.text.why_hatch = 'a function'; e.forms.judge = {who: 'anyone', starts: 'act', needs: [], steps: [], effects: [], hatch: {module: `prov-1220${'ab'.repeat(32)}`, reads: [{field: 'water'}], steps_most: 10, answers: 'verdict', why: 'why_hatch'}}; }),
  drawn: () => mk(0, 'drawn', e => { e.looks.shape.shapes.find(s => s.role === 'lid').role = 'cap'; }),
  // #8405: the sawhorse as it was before #8375, its one stand point at the middle, two of its places beyond an arm
  reach: () => { const e = JSON.parse(readFileSync(`${root}content/kinds/furniture/sawhorse.json`, 'utf8')); e.kind = 'fixture:reach'; e.points = {side: {role: 'stand', at_mm: [0, 0, 750], yaw_mdeg: 180000}}; return JSON.stringify(e, null, 2); },
  // #9497: a listed kind (the bench) with a new place written before the two that worlds have
  'slot-order': () => mk(1, 'slot-order', e => { e.kind = 'eden:bench'; e.slots = {middle: {...e.slots.left}, ...e.slots}; }),
  refs: () => mk(0, 'refs', e => { e.forms.pour.effects.push({change: 'remove', what: 'this', event: 'used_up'}, {change: 'create', kind: 'fixture:missing', into: 'actor_hand', event: 'made'}); }),
};
const dir = mkdtempSync(join(tmpdir(), 'entry-fixtures-'));
const fixtureFile = rule => { const f = join(dir, `${rule}.json`); writeFileSync(f, FIX[rule]()); return f; };
test.after(() => rmSync(dir, {recursive: true, force: true}));
const run = (...args) => spawnSync(process.execPath, [CHECK, ...args], {encoding: 'utf8'});

test('A1: one fixture per rule fails with that rule\'s finding and nothing else', () => {
  for (const rule of RULES) {
    const file = fixtureFile(rule);
    const {findings} = C.checkText(readFileSync(file, 'utf8'));
    const rows = rule === 'refs' ? C.checkFiles([file], [file]).flatMap(r => r.findings) : findings;
    assert.ok(rows.length > 0, `${rule}: expected a finding`);
    assert.deepEqual([...new Set(rows.map(f => f.rule))], [rule], `${rule}: ${JSON.stringify(rows)}`);
    for (const f of rows) assert.ok(f.path && f.reason && f.fix && 'form' in f && 'field' in f, `${rule}: a finding names form, field and fix`);
    const r = run(file);
    assert.equal(r.status, 1, `${rule}: exits non-zero`);
    assert.ok(r.stdout.includes(`"rule":"${rule}"`), `${rule}: named in the output`);
  }
});

test('#9210: an act that gives a Soul a place and also changes its thing is warned about, by name, and not refused', () => {
  // a bench that counts who has sat on it: no game, and correct, but two can no longer walk up to it at once
  const bench = (fn) => mk(1, 'counting-bench', e => { e.state = {...e.state, sat: {n: 28, type: 'int', min: 0, max: 1000, default: 0, unit: 'count', audience: {rule: 'everyone'}}}; fn(e); });
  const count = {change: 'set', field: 'sat', by: 1, event: 'counted'};
  const counts = C.checkText(bench(e => { e.forms.sit.effects.push(count); }));
  assert.deepEqual(counts.findings, []);
  assert.deepEqual(counts.warnings.map(w => [w.rule, w.form, w.path]), [['seat-holds-thing', 'sit', `forms.sit.effects.${ex(1).forms.sit.effects.length}`]]);
  assert.match(counts.warnings[0].reason, /"sit".*"set" on "sat".*whole thing is held/);
  assert.match(counts.warnings[0].fix, /an act of its own/);
  // the way out it names passes: the count is an act of its own
  const apart = C.checkText(bench(e => { e.forms.count_me = {who: 'anyone', starts: 'act', needs: [], steps: [], effects: [count]}; }));
  assert.deepEqual([apart.findings, apart.warnings], [[], []]);
  // a value the sitter sets is the same whoever sets it: the world holds only the place for it
  assert.deepEqual(C.checkText(bench(e => { e.forms.sit.effects.push({change: 'set', field: 'sat', to: 1, event: 'counted'}); })).warnings, []);
  // #10388: nor is it held for one taken from a count into the sitter's own hand; the world asks the count again as it is taken
  const takes = [{change: 'set', field: 'sat', by: -1, event: 'counted'}, {change: 'create', kind: 'eden:ladle', into: 'actor_hand', event: 'counted'}];
  assert.deepEqual(C.checkText(bench(e => { e.forms.sit.needs.push({need: 'state', field: 'sat', at_least: 1}); e.forms.sit.effects.push(...takes); })).warnings, []);
  // but it is where the act's need asks for too little, or the act begins with a rise: whoever came too late could not be told
  const low = (at_least, rises) => C.checkText(bench(e => { const f = e.forms.sit; f.needs.push({need: 'state', field: 'sat', at_least}); f.effects.push(...takes); if (rises) f.steps.unshift({step: 'rise'}); })).warnings.map(w => w.rule);
  assert.deepEqual([low(1, false), low(0, false), low(1, true)], [[], ['seat-holds-thing'], ['seat-holds-thing']]);
  // and where the act also sets that count to a value
  assert.deepEqual(C.checkText(bench(e => { const f = e.forms.sit; f.needs.push({need: 'state', field: 'sat', at_least: 1}); f.effects.push(...takes, {change: 'set', field: 'sat', to: 1, event: 'counted'}); })).warnings.map(w => w.rule), ['seat-holds-thing']);
  const file = join(dir, 'counting-bench.json');
  writeFileSync(file, bench(e => { e.forms.sit.effects.push(count); }));
  const r = run(file);
  assert.equal(r.status, 0, r.stdout + r.stderr);
  assert.ok(r.stdout.includes('"warnings":[{"rule":"seat-holds-thing","form":"sit"'), r.stdout);
});

test('a place that names a kind larger than its room is worth a look, and is not refused', () => {
  const holds = (name, slot) => { const f = join(dir, `${name}.json`); writeFileSync(f, mk(1, name, e => { e.slots.shelf = {admits: 'thing', most: 1, at_mm: [0, 460, 0], ...slot}; })); return f; };
  const kettle = `${root}content/kinds/kitchen/kettle.json`, [w, h, d] = ex(0).geometry.bounds_mm;
  const said = (name, slot) => { const f = holds(name, slot), r = C.checkFiles([f], [f, kettle, ...EXAMPLES, `${root}content/kinds/body/humanoid.json`])[0]; return [r.findings, r.warnings.map(x => [x.rule, x.path])]; };
  const larger = [['place-names-larger', 'slots.shelf.fits_mm']];
  assert.deepEqual(said('low-shelf', {kinds: ['eden:kettle'], fits_mm: [w, h - 1, d]}), [[], larger], 'too low');
  assert.deepEqual(said('fit-shelf', {kinds: ['eden:kettle'], fits_mm: [w, h, d]}), [[], []], 'just room');
  assert.deepEqual(said('turned-shelf', {kinds: ['eden:kettle'], fits_mm: [d, h, w]}), [[], []], 'turned a quarter');
  assert.deepEqual(said('any-shelf', {fits_mm: [1, 1, 1]}), [[], []], 'names no kind: the world asks the size');
});

test('#12096: a place for several on a tall thing that states no room of its own is worth a look: the world lets one in', () => {
  const of = (file, change) => { const e = JSON.parse(readFileSync(`${root}content/kinds/${file}.json`, 'utf8')); change(e); const f = join(dir, 'several.json'); writeFileSync(f, JSON.stringify(e)); return C.checkFiles([f], [f, `${root}content/kinds/body/humanoid.json`])[0].warnings.map(w => [w.rule, w.path]); };
  const roomless = e => { delete e.slots.red_cabin.fits_mm; };
  assert.deepEqual(of('rides/cable_car', () => {}), [], 'its cabins state their room');
  assert.deepEqual(of('rides/cable_car', roomless), [['place-holds-one', 'slots.red_cabin.fits_mm']]);
  assert.deepEqual(of('rides/cable_car', e => { roomless(e); e.slots.red_cabin.most = 1; }), [], 'it says one');
  assert.deepEqual(of('containers/tent', () => {}), [], 'a low thing is the room itself');
});

test('#9210: a dancer\'s moves on its own place are no change to the floor, and four sit in at the card table at once', () => {
  const of = f => C.checkText(readFileSync(`${root}content/kinds/${f}.json`, 'utf8')).warnings;
  assert.deepEqual([of('together/dance_floor'), of('games/card_table'), of('seating/bench')], [[], [], []]);
});

test('a part that lists no places is worth a look where the thing has places of more than one sort, and passes', () => {
  const gate = change => { const e = JSON.parse(readFileSync(`${root}content/kinds/containers/field_gate.json`, 'utf8')); change(e.forms.open.takes.side); return C.checkText(JSON.stringify(e)); };
  const bare = gate(side => { delete side.of; });
  assert.deepEqual(bare.findings, []);
  assert.deepEqual(bare.warnings.map(w => [w.rule, w.path]), [['part-any-place', 'forms.open.takes.side']]);
  assert.match(bare.warnings[0].reason, /stand points, grip points/);
  assert.deepEqual(gate(() => {}).warnings, []);
  // rooms alone: any of them fits, so nothing is said
  assert.deepEqual(C.checkText(readFileSync(`${root}content/kinds/places/house.json`, 'utf8')).warnings, []);
  for (const of of [[], ['front', 'front'], ['cellar'], 'front']) assert.ok(gate(side => { side.of = of; }).findings.some(x => x.path === 'forms.open.takes.side.of'), JSON.stringify(of));
});

test('card: a card with a purpose text over 80 characters is refused, with the field and the fix', () => {
  const long = JSON.parse(FIX.card()); long.card = {text: 'card'}; long.text.card = 'A kettle: fill it, switch it on, and it boils water for tea, which you can then pour into a cup.';
  const f = C.checkText(JSON.stringify(long)).findings;
  assert.deepEqual(f.map(x => x.rule), ['card']);
  assert.equal(f[0].field, 'card');
  assert.match(f[0].fix, /80/);
  const none = C.checkText(FIX.card()).findings;
  assert.deepEqual(none.map(x => [x.rule, x.path]), [['card', 'card']]);
  assert.match(none[0].fix, /"card"/);
});

test('A1: a finding names the form and the field', () => {
  const f = C.checkText(FIX.targets()).findings[0];
  assert.equal(f.form, 'sit');
  assert.equal(f.path, 'forms.sit.takes.seat.select.of');
  assert.match(f.fix, /free_slots/);
});

test('A1: the rules the format already makes impossible are reported under their rule', () => {
  const kettle = JSON.parse(readFileSync(EXAMPLES[0], 'utf8'));
  const rule = e => [...new Set(C.checkText(JSON.stringify(e)).findings.map(f => f.rule))];
  const a = structuredClone(kettle); a.forms.switch_on.steps[0] = {step: 'teleport'};
  assert.deepEqual(rule(a), ['engine-names']);
  const b = structuredClone(kettle); b.forms.switch_on.effects[1].after_ticks = 3000;
  assert.deepEqual(rule(b), ['exact']);
  const c = structuredClone(kettle); c.forms.switch_on.steps.push({step: 'wait', us: 0});
  assert.deepEqual(rule(c), ['no-waiting']);
  const d = structuredClone(kettle); d.forms.switch_on.effects.push({change: 'create', kind: 'eden:kettle', into: 'nowhere', event: 'made'});
  assert.deepEqual(rule(d), ['makes']);
});

test('A2: the three example entries pass, as a family and as the whole folder', () => {
  for (const args of [[], ['check'], ['check', 'kitchen'], ['seating'], ...EXAMPLES.map(p => [p])]) {
    const r = run(...args);
    assert.equal(r.status, 0, `${args.join(' ')}: ${r.stdout}`);
    assert.match(r.stdout.trim().split('\n').at(-1), /"ok":true/);
  }
  assert.equal(run('nosuchfamily').status, 2);
});

test('A3: 1,000 entries are checked in under 10 seconds', () => {
  const dir = mkdtempSync(join(tmpdir(), 'entry-check-'));
  try {
    mkdirSync(join(dir, 'many'));
    const texts = EXAMPLES.map(p => readFileSync(p, 'utf8'));
    for (let i = 0; i < 1000; i++) writeFileSync(join(dir, 'many', `k${i}.json`), texts[i % 3].replace(/"kind": "eden:(\w+)"/, `"kind": "eden:$1_${i}"`));
    const t = performance.now();
    const r = run(join(dir, 'many'));
    const took = performance.now() - t;
    assert.equal(r.status, 0, r.stdout.slice(-300));
    assert.equal(JSON.parse(r.stdout.trim().split('\n').at(-1)).checked, 1000);
    assert.ok(took < 10000, `took ${Math.round(took)} ms`);
    console.log(`1000 entries checked in ${Math.round(took)} ms`);
  } finally { rmSync(dir, {recursive: true, force: true}); }
});

test('0.134 B2: a body\'s family may hold up to 48 forms (it cannot be split); a thing still at most 32', () => {
  const humanoid = JSON.parse(readFileSync(`${root}content/kinds/body/humanoid.json`, 'utf8'));
  const forms = n => Object.fromEntries(Array.from({length: n}, (_, i) => [`move_${i}`, {who: 'anyone', starts: 'act', needs: [], steps: [{step: 'move', move: 'wave'}], effects: []}]));
  const bounded = e => (C.checkText(JSON.stringify(e)).findings ?? []).filter(f => f.rule === 'bounded' && f.field === 'forms');
  assert.ok(Object.keys(humanoid.forms).length > C.BUDGET.forms, 'the humanoid holds more than a thing may');
  assert.deepEqual(bounded(humanoid), [], 'the humanoid family is within its budget');
  assert.deepEqual(bounded({...humanoid, forms: forms(48)}), []);
  assert.equal(bounded({...humanoid, forms: forms(49)}).length, 1, 'a family over 48 is refused');
  assert.equal(bounded({...humanoid, owner: 'thing', forms: forms(33)}).length, 1, 'a thing over 32 is refused');
});

test('#6592: a role\'s part is a form of the body\'s kind that takes no thing or place; any other act is refused by name', () => {
  const body = `${root}content/kinds/body/humanoid.json`, floor = JSON.parse(readFileSync(`${root}content/kinds/together/dance_floor.json`, 'utf8'));
  const withAct = act => { const e = structuredClone(floor); e.roles.dancer.part.act = act; const f = join(dir, `part-${act}.json`); writeFileSync(f, JSON.stringify(e)); return f; };
  const findings = act => C.checkFiles([withAct(act)], [withAct(act), body]).flatMap(r => r.findings);
  assert.deepEqual(findings('dance'), []);
  assert.deepEqual(findings('cheer'), [], 'a form that takes nothing');
  const [none] = findings('moonwalk');
  assert.deepEqual([none.rule, none.path, none.field], ['refs', 'roles.dancer.part.act', 'dancer']);
  assert.match(none.reason, /"moonwalk" is not a form of eden:humanoid/);
  const [thing] = findings('wave_at');
  assert.match(thing.reason, /"wave_at" of eden:humanoid takes toward \(thing\): a part takes no thing or place/);
  assert.equal(findings('go_to')[0].path, 'roles.dancer.part.act', 'a place is refused too');
  const r = run(`${root}content/kinds/together/dance_floor.json`, `${root}content/kinds/games/chess_table.json`);
  assert.equal(r.status, 0, r.stdout);
});

test('#6375: a timer form whose only "arming" is a need on a timed field\'s crossing is refused way-out; one a form arms is not', () => {
  const e = JSON.parse(FIX.bounded()); e.kind = 'fixture:crossing'; e.links.listener.most = 40;
  e.state.left_us = {n: 40, type: 'timed', unit: 'us', default: {value: 3600000000, per_s: -1000000, set_us: 0}, min: 0, audience: {rule: 'everyone'}};
  e.forms.lapse = {who: 'world', starts: 'timer', needs: [{need: 'state', field: 'left_us', at_most: 0}], steps: [], effects: [{change: 'remove', what: 'this', event: 'lapsed'}]};
  const found = C.checkText(JSON.stringify(e)).findings;
  assert.deepEqual(found.map(f => [f.rule, f.path]), [['way-out', 'forms.lapse']], JSON.stringify(found));
  const armedByAForm = structuredClone(e); Object.values(armedByAForm.forms).find(f => f.starts === 'act').effects.push({change: 'timer', form: 'lapse', after_us: 3600000000, event: 'lapse_armed'});
  assert.deepEqual(C.checkText(JSON.stringify(armedByAForm)).findings, []);
});

test('#8186: a form for its holder on a kind that offers no way to hold it is refused way-out; a take, or a drive seat, is a way', () => {
  // the kettle with its take gone: its fill and pour are for whoever holds it, and nothing it offers puts it in a hand
  const e = JSON.parse(mk(0, 'unheld', x => { delete x.forms.take; }));
  const found = C.checkText(JSON.stringify(e)).findings;
  assert.deepEqual(found.map(f => [f.rule, f.path]), [['way-out', 'forms.fill.who'], ['way-out', 'forms.pour.who']], JSON.stringify(found));
  assert.match(found[0].fix, /take/);
  assert.deepEqual(C.checkText(JSON.stringify(ex(0))).findings, [], 'with its take, the kettle passes');
  // not the kettle: a vehicle's holder is whoever sits in its drive seat, a slot that admits a body
  const boat = JSON.parse(mk(0, 'boat', x => {
    delete x.forms.take; delete x.forms.pour; x.forms.fill.needs = x.forms.fill.needs.filter(n => n.need !== 'held_by_actor');
    x.slots = {...x.slots, stern: {admits: 'body', posture: 'sit', most: 1, at_mm: [0, 500, 0]}};
    x.vehicle = {drive: 'stern', steer: 'fill', speed_mm_s: 1000, ground: 'deep_water'};
  }));
  assert.deepEqual(C.checkText(JSON.stringify(boat)).findings.filter(f => f.rule === 'way-out'), [], 'a drive seat a body can take');
});

test('#8533: an act\'s count, thing or slot argument needs a published value: a how-to step\'s value, a choice list or a selector', () => {
  const targets = e => C.checkText(JSON.stringify(e)).findings.filter(f => f.rule === 'targets').map(f => f.path);
  // a count no how-to step gives
  const pour = JSON.parse(mk(0, 'count', x => { x.forms.pour.takes = {...x.forms.pour.takes, grams: {type: 'count'}}; x.forms.pour.effects.push({change: 'set', field: 'water', to: {arg: 'grams'}, event: 'measured'}); }));
  assert.deepEqual(targets(pour), ['forms.pour.takes.grams']);
  pour.howtos = {...pour.howtos, measure: {text: 'card', steps: [{form: 'pour', args: {grams: 1}}]}};
  assert.deepEqual(targets(pour), [], 'a how-to step that gives the count passes');
  delete pour.howtos.measure; pour.forms.pour.takes.grams.default = 1;
  assert.deepEqual(targets(pour), [], 'a count that states what it is when left out passes (#10154)');
  // a thing or slot with no selector
  const bench = ex(1); delete bench.forms.sit.takes.seat.select;
  assert.deepEqual(targets(bench), ['forms.sit.takes.seat']);
  bench.forms.sit.takes.seat.of = Object.keys(bench.slots).filter(s => bench.slots[s].admits === 'body').slice(0, 1);
  assert.deepEqual(targets(bench), [], 'a slot with its choices listed passes');
});

test('#8585: a selector may ask for a thing that has a state field, by its name', () => {
  const findings = e => C.checkText(JSON.stringify(e)).findings.map(f => `${f.rule} ${f.path}`);
  const pitcher = JSON.parse(readFileSync(`${root}content/kinds/water/pitcher.json`, 'utf8'));
  assert.equal(pitcher.forms.pour.takes.into.select.has, 'water');
  assert.deepEqual(findings(pitcher), [], 'the pitcher pours into a thing that has water');
  for (const bad of [7, 'Water', '', ['water']]) {
    const e = structuredClone(pitcher); e.forms.pour.takes.into.select.has = bad;
    assert.ok(findings(e).some(f => f.endsWith('forms.pour.takes.into.select.has')), `has ${JSON.stringify(bad)} is refused`);
  }
});

test('#9535: a kind misspelt in a selector\'s list, or in a place\'s, is refused where it stands, with the nearest name', () => {
  const kinds = ['kitchen/sink', 'kitchen/tap', 'washing/washbasin', 'water/rain_collector'].map(p => `${root}content/kinds/${p}.json`);
  const can = JSON.parse(readFileSync(`${root}content/kinds/garden/watering_can.json`, 'utf8'));
  can.kind = 'fixture:can'; can.forms = {...can.forms}; delete can.forms.water;
  const refs = list => {
    can.forms.fill.takes.from.select.kind = list;
    const file = join(dir, 'listed.json'); writeFileSync(file, JSON.stringify(can));
    return C.checkFiles([file], [file, ...kinds]).flatMap(r => r.findings).filter(f => f.path.startsWith('forms.fill'));
  };
  assert.deepEqual(refs(['eden:tap', 'eden:sink']), []);
  const at = 'forms.fill.takes.from.select.kind.1';
  const [slip, ...rest] = refs(['eden:tap', 'eden:washbasn']);
  assert.deepEqual([slip.rule, slip.path, rest], ['refs', at, []]);
  assert.match(slip.reason, /eden:washbasn, which is not loaded/);
  assert.match(slip.fix, /did you mean eden:washbasin\?/);
  const [other] = refs(['eden:tap', 'eden:paddling_pool']);
  assert.equal(other.path, at);
  assert.doesNotMatch(other.fix, /did you mean/, 'nothing is near it');
  // the same of the kinds a place takes
  const bench = ex(1); bench.kind = 'fixture:shelf';
  bench.slots = {...bench.slots, rack: {admits: 'thing', kinds: ['eden:tap', 'eden:snk'], most: 1, at_mm: [0, 500, 0], fits_mm: [400, 400, 400]}};
  const file = join(dir, 'place.json'); writeFileSync(file, JSON.stringify(bench));
  const placed = C.checkFiles([file], [file, ...kinds]).flatMap(r => r.findings);
  assert.deepEqual(placed.map(f => [f.rule, f.path]), [['refs', 'slots.rack.kinds.1']], JSON.stringify(placed));
  assert.match(placed[0].fix, /did you mean eden:sink\?/);
});

test('#11696: the check itself says which shape a page would not draw', () => {
  const e = ex(0); e.kind = 'fixture:hopper';
  const said = shapes => C.checkText(JSON.stringify({...e, looks: {shape: {shapes}}})).findings.filter(f => f.rule === 'drawn');
  const loft = {kind: 'loft', at: [0, 0, 0], h: 500, polygon: [[-300, -300], [300, -300], [300, 300], [-300, 300]], top: [[-100, -100], [100, -100], [100, 100], [-100, 100]]};
  assert.deepEqual(said([loft]), []);
  assert.match(JSON.stringify(said([{...loft, top: loft.top.slice(1)}])), /looks\.shape\.shapes\.0/);
  assert.match(JSON.stringify(said([{kind: 'arch', at: [0, 500, 0], size: [900, 1000, 200], polygon: loft.polygon}])), /an extrude with that outline/);
});
