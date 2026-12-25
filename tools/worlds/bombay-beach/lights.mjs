// The lamps of Bombay Beach at night (#10723): a bare bulb by the door of about one home in twelve, a few street lamps far
// apart, a lit arrow at the inn, a greenish tube at the shop, a lamp at the café. Everything else stays dark: that contrast is the town's
// night. They are plain kinds with a light of their own (kinds.mjs), painted into the page's one map of lights; no light
// source is added to any program.
import { avenueX as X, streetZ as Z } from './layout.mjs';
import * as T from './town.mjs';

const r2 = (v) => Math.round(v * 100) / 100, r3 = (v) => Math.round(v * 1000) / 1000;
/** Where a home's lamp hangs in the home's own frame, and the way it looks: beside the door, its back to the wall. */
const BY_DOOR = { trailer: [1.91, 0.8, Math.PI / 2], house: [0.1, 3.31, 0] };
/** Which homes, by number: spread over the town, with some that people pass on 2nd Street and on Avenue E. */
const HOMES = T.houses().map((home, i) => ({ ...home, n: i + 1 })).filter(({ n, what }) => BY_DOOR[what] && ([43, 70, 148, 157, 167].includes(n) || n % 13 === 4));
const byDoor = HOMES.map(({ what, p, r, n }) => { const [x, z, turn] = BY_DOOR[what], s = Math.sin(r), c = Math.cos(r); return { op: 'place', def: n % 3 === 1 ? 'door-lamp-white@1' : 'door-lamp@1', p: [r2(p[0] + x * c + z * s), r2(p[1] - x * s + z * c)], r: r3((r + turn) % (2 * Math.PI)) }; });
/** Street lamps at four corners, on the side without poles; the arm reaches over the crossing. */
const streets = [['a', '1st'], ['e', '2nd'], ['e', '4th'], ['g', '3rd']].map(([a, z]) => ({ op: 'place', def: 'street-light@1', p: [r2(X(a) - 6.8), r2(Z(z) + 6.8)], r: r3(Math.PI * 0.75) }));
export const lights = [
  ...byDoor, ...streets,
  // the arrow clear of the inn's own sign, as one comes up Avenue A; two bulbs under the inn's porch
  { op: 'place', def: 'lit-arrow@1', p: [r2(T.INN.at[0] - 21.5), r2(T.INN.at[1] + 10.5)], r: 0 },
  ...[-2.3, 2.3].map((b) => ({ op: 'place', def: 'door-lamp@1', p: [r2(T.INN.at[0] - 4.58), r2(T.INN.at[1] + b)], r: r3(-Math.PI / 2) })),
  { op: 'place', def: 'tube-lamp@1', p: [r2(T.MARKET.at[0] - 4.58), r2(T.MARKET.at[1] + 2.4)], r: r3(-Math.PI / 2) },
  { op: 'place', def: 'street-light@1', p: [r2(T.CAFE.at[0] - 11.5), r2(T.CAFE.at[1] - 10)], r: r3(Math.PI * 0.25) },
];
