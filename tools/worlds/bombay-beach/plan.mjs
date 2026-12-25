// Draws the plan of Bombay Beach and its land as an SVG, from layout.mjs alone: north up, a compass, a scale, and metres
// from the camp. `node tools/worlds/bombay-beach/plan.mjs <out.svg> [--town]`: the whole land, or the town alone with every lot.
import { writeFileSync } from 'node:fs';
import * as L from './layout.mjs';
import * as T from './town.mjs';

const [X0, Z0, X1, Z1] = [-2250, -2050, 2250, 2150], K = 0.36, w = (X1 - X0) * K, h = (Z1 - Z0) * K;
const X = (x) => +((x - X0) * K).toFixed(1), Y = (z) => +((z - Z0) * K).toFixed(1), P = (p) => p.map(([x, z]) => `${X(x)},${Y(z)}`).join(' ');
const line = (p, c, sw, more = '') => `<polyline points="${P(p)}" fill="none" stroke="${c}" stroke-width="${sw}" stroke-linejoin="round" stroke-linecap="round" ${more}/>`;
const area = (p, c, more = '') => `<polygon points="${P(p)}" fill="${c}" ${more}/>`;
const text = (x, z, s, { size = 15, c = '#2b2a27', a = 'start', b = '', turn = 0 } = {}) => `<text x="${X(x)}" y="${Y(z)}" font-size="${size}" fill="${c}" text-anchor="${a}" ${b ? 'font-weight="700"' : ''} ${turn ? `transform="rotate(${turn} ${X(x)} ${Y(z)})"` : ''} paint-order="stroke" stroke="#ffffffb0" stroke-width="3">${s}</text>`;
const dist = (p) => Math.round(Math.hypot(p[0], p[1]) / 10) * 10;
const o = [];
o.push(`<rect width="${w}" height="${h}" fill="#c9a883"/>`);
o.push(area(L.FAR_FLATS, '#d5cec3'));
o.push(area(L.FAN, '#8a9a66', 'opacity="0.4"'), area(L.BASIN, '#6f8050'), ...L.WASHES.map(([l, w]) => line(l, '#6f8050', w * K)));
o.push(line(L.OLD_SHORE, '#6f8050', 5, 'stroke-dasharray="9 5"'), ...L.BANDS.filter((b) => b[2] === 'salt').map((b) => area(L.band(b), '#ffffff')), ...L.SHORE_BANDS.filter((b) => b[2] !== 'flat').map((b) => area(L.shoreBand(b), b[2] === 'mud' ? '#a08f7c' : '#ffffff')));
o.push(area([...L.SHORE, [2700, 2300], [-2900, 2300]], '#33473b'));
for (const r of [500, 1000, 1500, 2000]) o.push(`<circle cx="${X(0)}" cy="${Y(0)}" r="${r * K}" fill="none" stroke="#2b2a27" stroke-opacity=".28" stroke-dasharray="3 6"/>`, text(r * 0.9848 + 8, r * 0.1736, `${r} m`, { size: 12, c: '#6a655c' }));
o.push(line(L.POWER, '#7a4b2b', 1.4, 'stroke-dasharray="1 6"'), line(L.RAILWAY, '#4b4744', 4), line(L.RAILWAY, '#dccdb4', 2, 'stroke-dasharray="5 5"'));
o.push(line(L.HIGHWAY, '#4d5563', 7), line(L.HIGHWAY, '#f3d36b', 1.2), line(L.ENTRY, '#6d6b68', 3.4));
o.push(line(L.CAMP_ROAD, '#a3835a', 4), line(L.NORTH_ROAD, '#a3835a', 4));
const [[wx, nz], [ex, sz]] = L.TOWN_BOX;
o.push(`<rect x="${X(wx)}" y="${Y(nz)}" width="${(ex - wx) * K}" height="${(sz - nz) * K}" fill="#e9dfcd"/>`);
for (const [, e] of L.AVENUES) o.push(line([[L.TOWN[0] + e, nz], [L.TOWN[0] + e, sz]], '#6d6b68', 2.6));
for (const [, s] of L.STREETS) o.push(line([[wx, L.TOWN[1] + s], [ex, L.TOWN[1] + s]], '#6d6b68', 2.6));
for (const t of T.houses()) o.push(`<rect x="${X(t.p[0] - 3)}" y="${Y(t.p[1] - 3)}" width="${6 * K}" height="${6 * K}" fill="#5f8f8a"/>`);
o.push(...L.BANK.lines.map((l) => line(l, '#8a6a48', L.BANK.width * K)));
o.push(line(L.BEACH_ROAD, '#a3835a', 4), line(L.BUS_ROUND, '#d9822b', 1.6), ...L.STOPS.map((s) => `<rect x="${X(s.at[0]) - 3}" y="${Y(s.at[1]) - 3}" width="6" height="6" fill="#d9822b" stroke="#fff"/>`));
const dot = (p, s, dx, dz, a = 'start', c = '#c0392b') => o.push(`<circle cx="${X(p[0])}" cy="${Y(p[1])}" r="5" fill="${c}" stroke="#fff" stroke-width="1.5"/>`, text(p[0] + dx, p[1] + dz, s, { a, b: 1, size: 14 }));
o.push(`<g transform="rotate(${(-L.RING.yaw * 180) / Math.PI} ${X(L.RING.at[0])} ${Y(L.RING.at[1])})"><ellipse cx="${X(L.RING.at[0])}" cy="${Y(L.RING.at[1])}" rx="${L.RING.rx * K}" ry="${L.RING.rz * K}" fill="none" stroke="#2b2a27" stroke-width="3" stroke-dasharray="3 2"/></g>`);
o.push(line([L.PIER.from, L.PIER.to], '#7a4b2b', 4));
dot([0, 0], 'The camp (Mars)', 25, 15, 'start', '#8e2bb0');
o.push(text(-250, -110, 'Tyre ring', { a: 'end', b: 1 }));
dot(T.INN.at, `The inn, ${dist(T.INN.at)} m`, -45, 10, 'end'); dot(T.CAFE.at, `The café, ${dist(T.CAFE.at)} m`, 20, 0); dot(L.BEACH, `The beach, ${dist(L.BEACH)} m`, -30, 30, 'end');
o.push(text(L.PIER.to[0] + 20, L.PIER.to[1] + 15, `The pier, ${dist(L.PIER.to)} m`, { b: 1, size: 14 }));
o.push(text(L.TOWN[0], nz - 25, 'Bombay Beach', { size: 21, b: 1, a: 'middle' }), text(L.TOWN[0], sz + 50, `Avenues A to H, 1st to 5th Street: ${ex - wx} x ${sz - nz} m`, { size: 12, a: 'middle' }));
o.push(text(-760, -430, 'Highway 111', { size: 15, b: 1, turn: -39, c: '#30363f' }), text(-900, -480, 'Railway and power line', { size: 14, turn: -39, c: '#5a3a22' }));
o.push(text(-480, 430, 'Camp road (dirt)', { size: 14, c: '#6d4f27', b: 1 }), text(-300, -430, 'North road (dirt)', { size: 14, c: '#6d4f27', b: 1 }), text(1560, -40, 'Bushy wash', { size: 16, b: 1, c: '#465328' }), text(1960, 640, 'Green basin', { size: 16, b: 1, c: '#465328' }));
o.push(text(150, 540, 'Old shore', { size: 14, c: '#465328', b: 1 }), text(250, 1250, 'Salt flats', { size: 17, c: '#8a8169' }), text(100, 2030, 'Salton Sea', { size: 26, b: 1, c: '#cfe0d6' }));
for (const [k, b] of Object.entries(L.STAGES)) o.push(`<rect x="${X(b[0])}" y="${Y(b[1])}" width="${(b[2] - b[0]) * K}" height="${(b[3] - b[1]) * K}" fill="none" stroke="#b0302a" stroke-width="1.6" stroke-dasharray="10 6"/>`, text(b[2] - 15, b[1] + 48, `${k === 'whole' ? 'whole' : 'first'} stage: ${b[2] - b[0]} x ${b[3] - b[1]} m`, { size: 13, c: '#b0302a', a: 'end' }));
o.push(`<g transform="translate(${X(-1780)} ${Y(-1700)})"><circle r="34" fill="#ffffffc0" stroke="#2b2a27"/><path d="M0-28 7 0H-7Z" fill="#b0302a"/><path d="M0 28 7 0H-7Z" fill="#2b2a27"/><g font-size="14" font-weight="700" text-anchor="middle"><text y="-39">N</text><text y="51">S</text><text x="46" y="5">E</text><text x="-46" y="5">W</text></g></g>`);
o.push(`<g transform="translate(${X(-1600)} ${Y(-1690)})" font-size="13"><path d="M0 0H${500 * K}M0-6V6M${250 * K}-4V4M${500 * K}-6V6" stroke="#2b2a27" stroke-width="2"/><text y="20">0</text><text x="${500 * K}" y="20" text-anchor="middle">500 m</text></g>`);
o.push(text(X0 + 20, Z1 - 15, 'Contains information from OpenStreetMap (openstreetmap.org/copyright), made available under the Open Database License (ODbL). Houses are invented.', { size: 11 }));
/** The town alone, 2 pixels a metre: its lots, what stands on them, the lanes and the named places. */
function townPlan() {
  const [x0, z0, x1, z1] = [L.TOWN_BOX[0][0] - 45, L.TOWN_BOX[0][1] - 90, L.TOWN_BOX[1][0] + 45, L.TOWN_BOX[1][1] + 40], k = 2, q = [], P2 = ([x, z]) => [(x - x0) * k, (z - z0) * k];
  const strip = ([a, b], w, c) => { const [p, r] = [P2(a), P2(b)]; q.push(`<path d="M${p}L${r}" stroke="${c}" stroke-width="${w * k}"/>`); };
  const rect = (p, r, w, d, c, more = '') => { const [x, y] = P2(p); q.push(`<rect x="${-w * k / 2}" y="${-d * k / 2}" width="${w * k}" height="${d * k}" fill="${c}" transform="translate(${x.toFixed(1)} ${y.toFixed(1)}) rotate(${(-r * 180 / Math.PI).toFixed(1)})" ${more}/>`); };
  const [[west, north], [east, south]] = L.TOWN_BOX, wide = L.WIDTH.street;
  q.push(`<rect width="${(x1 - x0) * k}" height="${(z1 - z0) * k}" fill="#d9c7ac"/>`);
  for (const line of T.LANES) strip(line, T.LANE_WIDTH, '#c4ac88');
  strip([L.ENTRY.at(-1), [west, north]], wide, '#8d8a86');
  for (const [, e] of L.AVENUES) strip([[L.TOWN[0] + e, north], [L.TOWN[0] + e, south]], wide, '#8d8a86');
  for (const [, s] of L.STREETS) strip([[west, L.TOWN[1] + s], [east, L.TOWN[1] + s]], wide, '#8d8a86');
  for (const l of T.lots) { const [a, b, c, d] = l.box; q.push(`<rect x="${(a - x0) * k}" y="${(b - z0) * k}" width="${(c - a) * k}" height="${(d - b) * k}" fill="${l.home ? '#e6d8bf' : 'none'}" stroke="#b9a27c" stroke-width=".7"/>`); }
  const LOOK = { trailer: [3.8, 11, '#ffffff'], house: [9, 6.6, '#b7b2a6'], caravan: [2.3, 4.6, '#e08a54'], ruin: [6, 6, '#8b8073'], hut: [2.8, 2.6, '#8f7c63'], car: [1.9, 4.5, '#3f6b8b'], pickup: [2, 5.4, '#3f6b8b'], wreck: [1.9, 4.5, '#8f4a2c'], shade: [3.2, 5.8, '#c9c6bd'], heap: [3, 2, '#6f4f34'], debris: [2.2, 1.9, '#6f4f34'], tree: [5, 5, '#6f8a45', 'rx="8"'], palm: [3, 3, '#3f8a4a', 'rx="4"'] };
  const order = ['tree', 'palm']; for (const t of T.town().sort((a, b) => order.includes(a.what) - order.includes(b.what))) if (LOOK[t.what]) { const [w, d, c, more] = LOOK[t.what]; rect(t.p, t.r, w, d, c, `stroke="#5a4c3a" stroke-width=".5" ${more ?? ''}`); }
  for (const [p, s] of T.TREES) rect(p, 0, 5.5 * s, 5.5 * s, '#6f8a45', 'rx="6"'); for (const p of T.PALMS) rect(p, 0, 3.4, 3.4, '#3f8a4a', 'rx="4"');
  for (const p of T.DRIVE_IN.rows) rect(p, Math.PI / 2, 1.9, 4.5, '#8f4a2c');
  const name = (p, r, w, d, s) => { rect(p, r, w, d, '#d2583a', 'stroke="#401a10"'); const [x, y] = P2(p); q.push(`<text x="${x}" y="${y - 14}" text-anchor="middle" font-size="17" font-weight="700" fill="#401a10" stroke="#fff" stroke-width="4" paint-order="stroke">${s}</text>`); };
  name(T.INN.at, 0, 9, 10, 'Inn'); name(T.CAFE.at, 0, 8, 7, 'Café'); name(T.MARKET.at, 0, 9, 8, 'Market'); name(T.FIRE_HOUSE.at, 0, 10, 12, 'Fire house'); name(T.MAST, 0, 3, 3, 'Mast'); name(T.COMMUNITY_HALL.at, 0, 20, 16, 'Hall and park'); name(T.CHURCH.at, 0, 11, 17, 'Church'); name(T.SETS.at, 0, 12, 1.5, 'Old sets'); name(T.DRIVE_IN.wall, 0, 0.6, 18, 'Drive-in'); name(T.NORTH_HALL.at, 0, 24, 9, 'North hall');
  for (const s of L.STOPS) rect(s.at, 0, 4, 4, '#d9822b', 'stroke="#fff"');
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${(x1 - x0) * k} ${(z1 - z0) * k}" width="${(x1 - x0) * k}" height="${(z1 - z0) * k}" font-family="Helvetica, Arial, sans-serif">${q.join('\n')}</svg>\n`;
}
const out = process.argv[2]; if (!out) throw new Error('usage: plan.mjs <out.svg>');
writeFileSync(out, process.argv.includes('--town') ? townPlan() : `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${w} ${h}" width="${w}" height="${h}" font-family="Helvetica, Arial, sans-serif">${o.join('\n')}</svg>\n`);
console.log(`${out}: camp to town centre ${dist(L.TOWN)} m, ${T.houses().length} houses`);
