// MEASURE ONLY (#4932): the drives `act drive:<place>` asks for in the town, as the client plans them, with the roads the
// template marks (`marked`), with only its asphalt marked (`paved`: neither North Road nor Beach Road), with the camp's road marked
// too (`camp`), and with none marked, as before (`none`). ARMS=<arm,arm> takes only those.
//   node rows.mjs <work folder: facts.json and the client's route.mjs> <template>
import { readFileSync, writeFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
const [work, template] = process.argv.slice(2);
const { nearestOn, routeOf, stopBefore } = await import(pathToFileURL(`${work}/route.mjs`));
const t = JSON.parse(readFileSync(template, 'utf8')), facts = JSON.parse(readFileSync(`${work}/facts.json`, 'utf8'));

const ways = t.batches.flatMap((b) => b.ops).filter((o) => o.op === 'place' && ['core/street@1', 'core/road@1'].includes(o.def))
  .map((o) => ({ id: o.name, name: o.about?.title, line: o.shape.path, wide: o.params.width, drive: o.params.drive }));
const marked = ways.filter((w) => w.drive), camp = [...marked, ways.find((w) => w.id === 'camp-road')], wide = ways.filter((w) => w.wide >= 6);
const arms = { marked: Object.assign([...marked], { marked: true }), camp: Object.assign(camp, { marked: true }), none: Object.assign(wide, { marked: false }),
  paved: Object.assign(marked.filter((w) => w.id !== 'north-road' && w.id !== 'beach-road'), { marked: true }) };
const asked = process.env.ARMS?.split(',') ?? Object.keys(arms);
console.log(`WAYS marked ${marked.length}: ${marked.map((w) => w.id).join(' ')}; as before ${wide.length}`);
writeFileSync(`${work}/ways.txt`, ways.map((w) => [w.id, Math.round(w.wide * 1e6), ...w.line.flat().map((v) => Math.round(v * 1e6))].join(' ')).join('\n'));

const middle = (r) => { let a = 0, x = 0, z = 0; r.forEach((p, i) => { const q = r[(i + 1) % r.length], k = p[0] * q[1] - q[0] * p[1]; a += k; x += (p[0] + q[0]) * k; z += (p[1] + q[1]) * k; }); return a ? [x / 3 / a, z / 3 / a] : r[0]; };
const inside = ([x, z], r) => r.reduce((s, a, i) => { const b = r[(i + 1) % r.length]; return (a[1] > z) !== (b[1] > z) && x < ((b[0] - a[0]) * (z - a[1])) / (b[1] - a[1]) + a[0] ? !s : s; }, false);
// Every thing by its title, as the client has it: at its own place, an area with its outline.
const titles = new Map(t.batches.flatMap((b) => b.ops).filter((o) => o.about?.title).map((o) => [o.name ?? o.id, o.about.title]));
const lines = t.batches.flatMap((b) => b.ops).filter((o) => o.op === 'place' && o.shape?.path && o.about?.title).map((o) => ({ name: o.about.title, line: o.shape.path }));
const one = new Map();
for (const e of facts.things) {
  const title = titles.get(e.name), ring = e.shape?.area?.map((q) => q.map((v) => v / 1000));
  if (title && !e.shape?.path && !one.has(title)) one.set(title, { name: title, ring, at: ring ? middle(ring) : [e.world[0] / 1000, e.world[2] / 1000] });
}
/** As the client's `driveAct`: where a car stops for this place, coming from `from`. */
const goal = (p, from, roads) => {
  if (p.line) {
    const here = nearestOn([{ line: p.line }], from), ends = [p.line[0], p.line.at(-1)].sort((a, b) => Math.hypot(b[0] - from[0], b[1] - from[1]) - Math.hypot(a[0] - from[0], a[1] - from[1]));
    return stopBefore(roads, here.off > 10 ? here.at : ends[0], from, roads).at;
  }
  const { at, ring } = p, stop = stopBefore(roads, at, from, { marked: roads.marked, most: ring ? Infinity : undefined });
  return !ring || inside(stop.at, ring) || Math.hypot(stop.at[0] - at[0], stop.at[1] - at[1]) <= 300 ? stop.at : at;
};
const rows = [];
/** One after another from where the car stands: `[x, z, yaw, metres and degrees]`, then the places' names. */
const trip = (what, start, names, only = asked) => {
  for (const arm of only.filter((a) => asked.includes(a))) {
    let from = start; const roads = arms[arm];
    rows.push('');
    names.forEach((n, i) => {
      const p = one.get(n) ?? lines.find((w) => w.name === n);
      if (!p) { console.log(`NO PLACE ${n}`); return; }
      const at = goal(p, from, roads), { legs } = Math.hypot(at[0] - from[0], at[1] - from[1]) > 1200 ? routeOf(roads, from, at) : { legs: [at] };
      rows.push([arm, `${what}>${n}`.replaceAll(' ', '_'), i ? '-' : `${start.slice(0, 2).map((v) => Math.round(v * 1e6)).join(',')},${start[2] * 1000}`, legs.map((l) => l.map((v) => Math.round(v * 1e6)).join(',')).join(';')].join(' '));
      from = at;
    });
  }
};
// Where the open car stands by the camp; on Avenue A before the inn, and on 2nd Street before the café, in the right lane.
const CAR = [-93.07, 29.02, 180], INN = [-1872, 890, 0], CAFE = [-1545, 927, 270];
const inCamp = ['Chiba', 'Campus Kitchen and Dining Hall', 'Mimos', 'Campus Showers', 'Dojo', 'Tool Camp and Library', 'Freeside and CoLab', 'West Racks', 'Campus Water Tank', 'Colab Hut 3', 'Toilet', 'Campus Shelter Element', 'Field Teal Sofa', 'Desert Tire Track', 'Camp Bus Stop'];
const town = ['Bombay Beach', 'The Inn', 'The Café', 'The Market', 'The Church', 'The Drive-In', 'The Camping Ground', 'The Beach', 'The Pier', 'Highway 111', 'Camp Road', 'Beach Road', 'Aisle of Palms', '1st Street', 'Avenue H', '4th Street'];
for (const n of town) trip('car', CAR, [n, 'Camp Bus Stop']);
for (const n of inCamp) { trip('car', CAR, [n, 'Camp Bus Stop']); trip('inn', INN, [n]); }
for (const n of ['Beach Road', 'The Beach', 'The Pier', 'Beach Bus Stop', 'The Swing in the Sea', 'The Ribs', 'The Ring of Posts', 'The Tyre Tower']) trip('cafe', CAFE, [n, 'The Inn'], ['marked', 'paved', 'none']);
writeFileSync(`${work}/rows.txt`, rows.join('\n'));
console.log(`ROWS ${rows.filter(Boolean).length}`);
