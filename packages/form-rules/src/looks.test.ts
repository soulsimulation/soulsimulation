import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { test } from 'node:test';
import { checkTable, declaredState, looks, NAME, TIME_OF_DAY, type LookRow } from './looks.ts';

const DIR = join(import.meta.dirname, '../cases/looks');
type Kind = { kind: string; state: Record<string, { type: string; values?: string[]; min?: number; max?: number }>; looks: { model: string; table: LookRow[] } };
const kinds: Record<string, Kind> = {};
for (const f of readdirSync(join(DIR, 'kinds'))) {
  const e = JSON.parse(readFileSync(join(DIR, 'kinds', f), 'utf8'));
  kinds[e.kind] = e;
}
const doc = JSON.parse(readFileSync(join(DIR, 'cases.json'), 'utf8'));

for (const c of doc.cases) {
  test(`looks: ${c.name}`, () => {
    const table = c.table ?? kinds[c.kind].looks.table;
    const input = { table, state: c.state, prev: c.prev, t_us: c.t_us, now_us: c.now_us, fields: c.kind ? kinds[c.kind].state : undefined };
    const got = looks(input);
    assert.deepEqual(JSON.parse(JSON.stringify(got)), c.expect);
    for (const p of Object.values(got)) for (const v of [p.rotate_mdeg, p.slide_mm, p.scale_permille, p.glow_permille, p.steam_permille, p.flame_permille, p.growth_permille, p.wilt_permille].flat()) if (v !== undefined) assert.ok(Number.isInteger(v));
    assert.deepEqual(looks(input), got, 'the same input gives the same answer');
  });
}

test('A3: at least ten distinct states are cases', () => {
  assert.ok(doc.cases.length >= 10);
});

test('every table in the cases passes its own check, and look names keep to what Engine v2 accepts', () => {
  for (const [name, e] of Object.entries(kinds)) {
    assert.deepEqual(checkTable(e.looks.table, e.state), [], name);
    assert.match(e.looks.model, NAME);
  }
  for (const c of doc.cases) if (c.table) assert.deepEqual(checkTable(c.table), [], c.name);
});

test('a table that is wrong is named, not drawn', () => {
  const bad = (row: unknown) => checkTable([row]);
  assert.ok(bad({ part: 'a', field: 'x', do: 'slide', at: { true: 1 } }).some((m) => m.includes('axis')));
  assert.ok(bad({ part: 'kettle#2', field: 'x', do: 'show', at: { true: 1 } }).some((m) => m.includes('.part')));
  assert.ok(bad({ part: 'é', field: 'x', do: 'show', at: { true: 1 } }).length > 0);
  assert.ok(bad({ part: 'a', field: 'x', do: 'scale', at: { true: 1.5 } }).some((m) => m.includes('whole')));
  assert.ok(bad({ part: 'a', field: 'x', do: 'fly', at: { true: 1 } }).some((m) => m.includes('.do')));
  assert.ok(bad({ part: 'a', field: 'x', do: 'scale', range: [5, 5], to: [1, 2] }).some((m) => m.includes('range')));
  assert.ok(bad({ do: 'pick', field: 'x', at: { a: 'bad name!' } }).length > 0);
  assert.ok(checkTable([{ part: 'a', field: 'nope', do: 'show', at: { true: 1 } }], { x: { type: 'bool' } }).some((m) => m.includes('field')));
});

test('a table of 64 rows is answered in well under a millisecond', () => {
  const table: LookRow[] = Array.from({ length: 64 }, (_, i) => ({ part: `p${i % 8}`, field: 'n', do: 'scale', axis: 'y', range: [0, 1000], to: [1, 1000] }));
  const t0 = performance.now();
  for (let i = 0; i < 1000; i++) looks({ table, state: { n: i % 1000 } });
  assert.ok((performance.now() - t0) / 1000 < 1);
});

test('a field that is not in thousandths drives a look as declared; a permille field held as a fraction is scaled back', () => {
  const table: LookRow[] = [{ part: 'bar', field: 'height_mm', do: 'slide', axis: 'y', range: [0, 400], to: [0, 400] }, { part: 'tea', field: 'fullness', do: 'scale', axis: 'y', range: [0, 1000], to: [1, 1000] }];
  const state = declaredState({ height_mm: 300, fullness: 0.5 }, { fullness: 'permille' });
  assert.deepEqual(state, { height_mm: 300, fullness: 500 });
  assert.deepEqual(JSON.parse(JSON.stringify(looks({ table, state }))), { bar: { slide_mm: [0, 300, 0] }, tea: { scale_permille: [1000, 500, 1000] } });
});

// SA-D1b (#2886): a look that follows a timed value is worked out on the viewer from the three stored numbers and world time.
const kettle = kinds['looks:timed_kettle'];
const filling = { level: { value: 0, per_s: 16, set_us: 5000000 } };
const levelAt = (now_us: number | bigint, state: Record<string, unknown> = filling) =>
  looks({ table: kettle.looks.table, state: state as never, now_us, fields: kettle.state }).fill?.scale_permille?.[1];

test('A1: one stored value rises smoothly for 60 s of world time, never falling, in steps of at most one permille', () => {
  let last = levelAt(5000000)!, rises = 0;
  for (let t = 5000000 + 50000; t <= 65000000; t += 50000) {   // every 50 ms of world time, from the one record
    const now = levelAt(t)!;
    assert.ok(now >= last && now - last <= 1, `at ${t} us: ${last} then ${now}`);
    if (now > last) rises++;
    last = now;
  }
  assert.equal(last, 960);
  assert.ok(rises >= 900, `rose ${rises} times`);
});

test('A2: two viewers at the same world time draw the same level, whenever each began watching', () => {
  const a = Array.from({ length: 61 }, (_, s) => levelAt(5000000 + s * 1000000));
  const b = Array.from({ length: 61 }, (_, s) => levelAt(5000000 + (60 - s) * 1000000)).reverse();
  assert.deepEqual(a, b);
});

test('a world time past 2^53 microseconds is read as a big integer', () => {
  const late = { level: { value: 0, per_s: 1, set_us: 9007199000000000n } };
  assert.equal(levelAt(9007199500000000n, late), 500);
});

test('a timed field passes the page hook as its three numbers, untouched', () => {
  assert.deepEqual(declaredState({ level: { value: 0, per_s: 16, set_us: 5000000 } }, { level: 'permille' }), { level: { value: 0, per_s: 16, set_us: 5000000 } });
});

test('a row that turns a part whole times goes on turning beyond its range; any other stops at its ends', () => {
  const turned = (to: [number, number], minute: number) => looks({ table: [{ part: 'hand', field: 'minute', do: 'rotate', axis: 'z', range: [0, 3600], to }], state: { minute } }).hand!.rotate_mdeg![2];
  assert.deepEqual([0, 900, 3600, 4500, 36_900, -900].map((m) => turned([0, -360_000], m)), [0, -90_000, -360_000, -90_000, -90_000, -270_000]);
  assert.deepEqual([4500, -900].map((m) => turned([0, 720_000], m)), [180_000, 540_000]);
  assert.deepEqual([4500, -900].map((m) => turned([0, -90_000], m)), [-90_000, 0]);
});

test('a part wound whole turns in its time is wound, there and back, and stops at the ends', () => {
  const table = [{ part: 'crank', field: 'open', do: 'rotate' as const, axis: 'x' as const, range: [0, 1] as [number, number], to: [0, 1_080_000] as [number, number], over_us: 4_000_000 }];
  const at = (open: number, prev: number, t_us: number) => looks({ table, state: { open }, prev: { open: prev }, t_us }).crank!.rotate_mdeg![0];
  assert.deepEqual([0, 1, 2, 3, 4, 9].map((s) => at(1, 0, s * 1_000_000)), [0, 270_000, 540_000, 810_000, 1_080_000, 1_080_000]);
  assert.deepEqual([0, 1, 4].map((s) => at(0, 1, s * 1_000_000)), [1_080_000, 810_000, 0]);
  const vice = (turned: number) => looks({ table: [{ part: 'vice', field: 'jaw', do: 'rotate', axis: 'x', range: [0, 100], to: [0, 14_400_000] }], state: { jaw: turned } }).vice!.rotate_mdeg![0];
  assert.deepEqual([90, 100].map(vice), [12_960_000, 14_400_000]);
});

test('a row of the time of day turns a clock\'s hands by the world\'s hour, with no state; nothing but a turn or a slide follows it', () => {
  const hand = (part: string, span: number): LookRow => ({ part, field: TIME_OF_DAY, do: 'rotate', axis: 'z', range: [0, span], to: [0, -360_000] });
  const table = [hand('hour', 43_200), hand('minute', 3600)], at = (h: number, m: number) => { const p = looks({ table, state: {}, day_s: h * 3600 + m * 60 }); return [p.hour!, p.minute!].map((x) => (0 - x.rotate_mdeg![2]) / 1000); };
  assert.deepEqual([at(3, 0), at(12, 0), at(14, 30), at(18, 0), at(23, 59)], [[90, 0], [360, 0], [75, 180], [180, 0], [359.5, 354]]);
  assert.deepEqual(looks({ table, state: {} }), {}); // the page does not know the hour yet: as built
  assert.deepEqual(checkTable(table, {}), []);
  const other: LookRow[] = [{ ...hand('lamp', 86_400), do: 'glow', axis: undefined, to: [0, 1000] }, { part: 'lamp', field: TIME_OF_DAY, do: 'show', at: { 0: 0 } }];
  assert.deepEqual(looks({ table: other, state: {}, day_s: 0 }), {});
  for (const row of [...other, { ...table[0], over_us: 1 }]) assert.match(checkTable([row], {}).join(), /the time of day turns or slides a part/);
  assert.match(checkTable([{ ...table[0], field: 'nope' }], {}).join(), /names a state field of the kind, or @time_of_day/);
});

test("a row touches only its own thing's parts, whatever the part is called", () => {
  const names = ['__proto__', 'constructor', 'toString', 'hasOwnProperty'];
  const kept = [Object.prototype, Object, Object.prototype.toString, Object.prototype.hasOwnProperty] as object[];
  const before = kept.map((o) => Object.getOwnPropertyNames(o).sort());
  try {
    for (const name of names) {
      const table = [
        { part: name, do: 'show', field: 'on', at: { true: 1, false: 0 } }, { part: name, do: 'rotate', axis: 'y', field: 'turn', range: [0, 90000], to: [0, 90000] },
        { do: 'pick', field: 'form', at: { a: name, b: 'leaf' } },
      ] as LookRow[];
      looks({ table, state: { on: false, turn: 90000, form: 'b' } });
      assert.deepEqual(kept.map((o) => Object.getOwnPropertyNames(o).sort()), before, name);
      assert.deepEqual(looks({ table: [{ part: 'lid', do: 'show', field: 'on', at: { true: 1, false: 0 } }] as LookRow[], state: { on: true } }), { lid: { show: true } });
    }
    const drawn = looks({ table: [{ part: 'constructor', do: 'show', field: 'on', at: { true: 1, false: 0 } }] as LookRow[], state: { on: false } });
    assert.deepEqual(Object.entries(drawn), [['constructor', { show: false }]]);
  } finally {
    kept.forEach((o, i) => { for (const k of Object.getOwnPropertyNames(o)) if (!before[i].includes(k)) Reflect.deleteProperty(o, k); });
  }
});

test('#12206: a throw row names its time, its two places and where the thing lies at each; no placement comes of it', () => {
  const row = { part: 'ball', do: 'throw', field: 'since', range: [500, 2000], thrown_by: 'threw', held_by: 'at', lies_mm: { near: [0, 30, 0], far: [0, 30, 9000] }, arc_mm: 600 };
  const places = { type: 'enum', values: ['near', 'far'] }, fields = { since: { type: 'timed', min: 0, max: 2000 }, threw: places, at: places, n: { type: 'int' } };
  assert.deepEqual(checkTable([row], fields), []);
  const wrong = (more: object) => checkTable([{ ...row, ...more }], fields).join('; ');
  assert.match(wrong({ field: 'n' }), /field: names a timed state field/);
  assert.match(wrong({ range: [2000, 500] }), /range: /);
  assert.match(wrong({ held_by: 'n' }), /held_by: names an enum/);
  assert.match(wrong({ lies_mm: { near: [0, 30, 0], here: [0, 30, 9000] } }), /far, a value of threw, has a place too/);
  assert.match(wrong({ lies_mm: { near: [0, 30, 0.5], far: [0, 30, 9000] } }), /lies_mm.near: /);
  assert.match(wrong({ arc_mm: -1 }), /arc_mm: /);
  assert.match(wrong({ to: [0, 1] }), /a throw has no to/);
  assert.match(checkTable([{ part: 'ball', do: 'show', field: 'at', at: { near: 1, far: 0 }, arc_mm: 5 }], fields).join(), /only a throw has a arc_mm/);
  assert.deepEqual(looks({ table: [row] as unknown as LookRow[], state: { since: { value: 0, per_s: 1000, set_us: 0 }, threw: 'near', at: 'far' }, now_us: 1_000_000 }), {});
});
