// finish.mjs <made file> <out>: the lamps' file as it goes into a world with Souls in it (after RdN8's reading and N6's tries).
// The zone goes: a running world refuses one with an outline while a Soul stands inside it (`edit.would-bury`). Its place stays
// (accepted with twelve Souls in it) and gets the zone's name, other names and sentence: `look` reads where one is from the place.
// The porch lamp moves out of the line of the breezeway; the next `make` from lamps.mjs has that by itself.
import { readFileSync, writeFileSync } from 'node:fs';
const [from, to] = process.argv.slice(2), e = JSON.parse(readFileSync(from, 'utf8')), plain = (k) => k.replace(/@.*/, '');
const one = (a, what) => { if (a.length !== 1) throw new Error(`${a.length} times ${what}`); return a[0]; };
const zone = one(e.nodes.filter((n) => plain(n.kind) === 'eden:zone'), 'the zone'), place = one(e.nodes.filter((n) => plain(n.kind) === 'eden:place'), 'its place');
if (JSON.stringify(zone.fields[11]) !== JSON.stringify(place.fields[11])) throw new Error('the place has another outline than the zone');
const others = e.nodes.filter((n) => n !== zone); if (JSON.stringify(others).includes(`"${zone.id}"`)) throw new Error('something names the zone');
e.nodes = others; for (const k of Object.keys(e.kinds ?? {})) if (plain(k) === 'eden:zone') delete e.kinds[k]; for (const k of Object.keys(e.revisions ?? {})) if (plain(k) === 'eden:zone') delete e.revisions[k];
e.words = { 'w-0': 'The Camp', 'w-1': 'camp\nthe camp\nMars College', 'w-2': 'The Mars College camp: its buildings, trailers and workshops, and the ring of tyres.' };
for (const [f, w] of [[4, 'w-0'], [101, 'w-1'], [106, 'w-2']]) place.fields[f] = { map: [[21, { id: w }]] };
delete place.fields[15]; // `eden:zone`, what the place was of: Mars 27's own places have no such field
const old = e.nodes.filter((n) => n.pose?.at[0] === 10000000 && n.pose.at[2] === -9000000); if (old.length) { one(old, 'the porch lamp').pose.at[0] = 4000000; old[0].pose.at[2] = -9500000; }
writeFileSync(to, JSON.stringify(e)); console.log(e.nodes.length, 'things', JSON.stringify(e.words), JSON.stringify(e.kinds), JSON.stringify(e.revisions));
