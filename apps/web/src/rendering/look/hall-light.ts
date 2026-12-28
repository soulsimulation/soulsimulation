// Light inside a closed hall (#9945): what its own walls send back. Under a shell of pale ribs and tinted panes most of the
// light on a rib has met another rib before, or has come through a pane; only a part comes straight from the floor.
//
//   plan    how much of the hall a place is, and how high it is there, a value a column, from the shell's own mask (shell-mask.ts)
//   seen    the shell once from the middle of the hall, in one even white light: how much of it is frame and how much pane,
//           the frame's own colour, and the colour a pane gives to what comes through it
//   sent    one light for the whole hall, some times a second: the sky through the panes, and the frame's share of what the
//           floor and the lamps throw at it, the times it goes to and fro added up
//
// ground-light.ts draws, and gives the result to the floor, to the grid's rays that meet a wall and to what looks up.
import * as THREE from 'three';
import { spread, type ShellMask } from './shell-mask.ts';

export type HallPlan = { nx: number; ny: number; nz: number; /** a byte a cell, x then y then z: how deep in the hall it is, 0 (HALL_DEEP m outside and more) to 255 (HALL_DEEP m inside); half is the middle of the wall */ deep: Uint8Array; /** two numbers a column: how much of the hall it is, 0 to 1, and the height of the hall there over the box's foot */ data: Float32Array; /** in the hall, not on its floor */ middle: THREE.Vector3; /** m² */ floor: number; /** the highest place, metres over the floor */ high: number };
/** Metres: this high and more is hall for certain; walls are looked for this far up from the foot; and so far to either side of
 *  a door the hall and the open run into one another. */
const HALL = 10, KNEE = 4, FADES = 15;
/** Metres: how far into the hall and out of it `HallPlan.deep` goes on counting. */
export const HALL_DEEP = 6;

/** Null: nothing is inside. The mask is made with a wide ball, and what is too tight for the ball is inside for it: the ground
 *  along the outside of a wall that leans out, too. So this goes on foot, round walls and through doors, from the high hall and
 *  from the open: a place belongs to what is nearer, and at a door one fades into the other. */
export function hallPlan(mask: MaskToPlan): HallPlan | null { const work = planHall(mask); for (;;) { const r = work.next(); if (r.done) return r.value; } }
type MaskToPlan = Pick<ShellMask, 'at' | 'fits' | 'outside' | 'box' | 'grid'>;
/** The same a slice at a time: on a hall of two hundred metres all of it is a few dozen milliseconds. */
export function* planHall(mask: MaskToPlan): Generator<void, HallPlan | null> {
  const { box, grid: { nx, ny, nz, dx, dy, dz } } = mask, data = new Float32Array(nx * nz * 2), columns: { n: number; x: number; z: number; low: number; top: number }[] = [];
  const wall = new Uint8Array(nx * nz), hall = new Float32Array(nx * nz).fill(Infinity), open = new Float32Array(nx * nz).fill(Infinity);
  const cells = new Uint8Array(nx * ny * nz);
  for (let k = 0; k < nz; k++, yield) for (let j = 0; j < ny; j++) for (let i = 0; i < nx; i++) {
    const x = box[0] + (i + 0.5) * dx, y = box[1] + (j + 0.5) * dy, z = box[2] + (k + 0.5) * dz;
    cells[(k * ny + j) * nx + i] = mask.at(x, y, z) ? mask.fits(x, y, z) ? HERE : SEALED : mask.outside(x, y, z) ? OPEN : 0;
  }
  if (!cells.includes(HERE)) cells.forEach((c, i) => { if (c === SEALED) cells[i] = HERE; });   // no room for the ball: the mask is all there is to go by
  yield* onFootIn(cells, [nx, ny, nz], [dx, dy, dz]);
  for (let k = 0; k < nz; k++, yield) for (let i = 0; i < nx; i++) {
    const n = k * nx + i, x = box[0] + (i + 0.5) * dx, z = box[2] + (k + 0.5) * dz; let low = -1, top = 0, here = false;
    for (let j = 0; j < ny; j++) {
      const cell = cells[(k * ny + j) * nx + i], out = cell === OPEN, inside = cell === HERE || cell === SEALED || cell === TIGHT;
      if (inside) { if (low < 0) low = j * dy; top = (j + 1) * dy; here ||= cell === HERE; }
      if ((j + 0.5) * dy < KNEE) { if (out) open[n] = 0; else if (!inside) wall[n] = 1; }
    }
    if (low < 0) continue;
    if (here && top - low >= HALL && !wall[n]) hall[n] = 0;
    data[n * 2] = 1; data[n * 2 + 1] = top; columns.push({ n, x, z, low, top });
  }
  if (!columns.length) return null;
  if (columns.some((c) => hall[c.n] === 0)) {   // else a low hall: the mask is all there is to go by
    yield* onFoot(hall, wall, nx, nz, dx, dz); yield* onFoot(open, wall, nx, nz, dx, dz);
    for (let n = 0; n < hall.length; n++) if (hall[n] < Infinity || open[n] < Infinity) {
      const t = Math.min(1, Math.max(0, open[n] === Infinity ? 1 : 0.5 + (open[n] - hall[n]) / (2 * FADES))); data[n * 2] = t * t * (3 - 2 * t);
    }
  }
  const share = (c: (typeof columns)[number]) => data[c.n * 2], all = columns.reduce((s, c) => s + share(c), 0), mean = (of: (c: (typeof columns)[number]) => number) => columns.reduce((s, c) => s + share(c) * of(c), 0) / all;
  const x = mean((c) => c.x), z = mean((c) => c.z), sure = columns.filter((c) => share(c) > 0.9);
  const at = (sure.length ? sure : columns).reduce((a, b) => (Math.hypot(b.x - x, b.z - z) < Math.hypot(a.x - x, a.z - z) ? b : a));
  return { nx, ny, nz, data, deep: yield* howDeep(cells, [nx, ny, nz], mask.grid), middle: new THREE.Vector3(at.x, box[1] + at.low + 0.3 * (at.top - at.low), at.z), floor: all * dx * dz, high: Math.max(...columns.map((c) => c.top - c.low)) };
}
/** How many ways out of the middle the outline has. */
export const WAYS = 48;
/** The hall from above in few numbers, for what has no texture left to read the plan from: two for each of `WAYS` directions
 *  out of its middle, the metres to where a place is half of the hall, and to either side of that how far it takes to be all
 *  of it or nothing: little at a wall, much at a door. A hall that bends round a corner comes out as far as its far end. */
export function outline({ nx, nz, data, middle }: Pick<HallPlan, 'nx' | 'nz' | 'data' | 'middle'>, { box, grid: { dx, dz } }: Pick<ShellMask, 'box' | 'grid'>): Float32Array {
  const out = new Float32Array(WAYS * 2), far = Math.hypot(nx * dx, nz * dz), step = Math.min(dx, dz) / 2;
  const share = (x: number, z: number) => { const i = Math.floor((x - box[0]) / dx), k = Math.floor((z - box[2]) / dz); return i < 0 || k < 0 || i >= nx || k >= nz ? 0 : data[(k * nx + i) * 2]; };
  for (let n = 0; n < WAYS; n++) {
    const a = n / WAYS * 2 * Math.PI, last = [0, 0, 0];   // the last place that is nearly all, half and hardly any of the hall
    for (let d = 0; d < far; d += step) { const s = share(middle.x + Math.cos(a) * d, middle.z + Math.sin(a) * d); [0.9, 0.5, 0.1].forEach((least, i) => { if (s >= least) last[i] = d; }); }
    out[n * 2] = last[1] + step / 2; out[n * 2 + 1] = Math.max(step, (last[2] - last[0]) / 1.2);   // a smooth step is at 0.1 and 0.9 a fifth from its ends
  }
  return out;
}
/** GLSL: how much of that hall `xz` out of its middle is, 0 to 1. `sides`: the name of the uniform with x the metres, y the softness. It is
 *  read where it stands and not handed over: a function takes a list as a copy of its own, for every pixel, and all 48 pairs copied cost a Mac 5 ms a picture. */
export const outlineGlsl = (sides: string) => /* glsl */`
float inOutline( vec2 out_ ) {
  float away = length( out_ ), way = fract( atan( out_.y, out_.x ) / 6.2831853 + 1.0 ) * ${WAYS.toFixed(1)}; int n = int( way ) % ${WAYS};
  vec2 side = mix( ${sides}[ n ], ${sides}[ ( n + 1 ) % ${WAYS} ], fract( way ) );
  return 1.0 - smoothstep( side.x - side.y, side.x + side.y, away );
}`;
/** What a cell is: a wall (0), the hall, the open, sealed off by the ball and not yet told apart, or sealed off and nearer to the open. */
const HERE = 1, OPEN = 2, SEALED = 3, TIGHT = 4;
/** Cells looked through before the page may go on. */
const PIECE = 1 << 14;
type Three = readonly [number, number, number];
/** Whatever is sealed off belongs to the hall or to the open, whichever is nearer round the walls. Shut in by walls on all sides it stays SEALED. */
function* onFootIn(cells: Uint8Array, [nx, ny, nz]: Three, [dx, dy, dz]: Three): Generator<void, void> {
  const far = new Float32Array(cells.length).fill(Infinity), row = nx * ny; let todo: number[] = [], done = 0;
  for (let i = 0; i < cells.length; i++) { if (i % PIECE === 0) yield; if (cells[i] === HERE || cells[i] === OPEN) { far[i] = 0; todo.push(i); } }
  while (todo.length) {
    const next: number[] = [];
    for (const at of todo) {
      if (++done % 4096 === 0) yield;
      const i = at % nx, j = Math.floor(at / nx) % ny, k = Math.floor(at / row), as = cells[at] === HERE ? HERE : TIGHT;
      const go = (to: number, way: number) => { if (cells[to] >= SEALED || (cells[to] === HERE && far[to] > 0)) if (far[at] + way < far[to] - 1e-3) { far[to] = far[at] + way; cells[to] = as; next.push(to); } };
      if (i > 0) go(at - 1, dx); if (i < nx - 1) go(at + 1, dx); if (j > 0) go(at - nx, dy); if (j < ny - 1) go(at + nx, dy); if (k > 0) go(at - row, dz); if (k < nz - 1) go(at + row, dz);
    }
    todo = next;
  }
}
/** `HallPlan.deep`: half the way to the open less half the way to the hall. So it goes over the same everywhere, a metre a metre
 *  through a wall and slower through a door, whatever stands above or below. */
function* howDeep(cells: Uint8Array, size: Three, grid: ShellMask['grid']): Generator<void, Uint8Array> {
  const hall = new Float32Array(cells.length), open = new Float32Array(cells.length), deep = new Uint8Array(cells.length), far = 2 * HALL_DEEP;
  for (let i = 0; i < cells.length; i++) { if (i % PIECE === 0) yield; hall[i] = cells[i] === HERE ? 0 : Infinity; open[i] = cells[i] === OPEN || cells[i] === TIGHT ? 0 : Infinity; }
  yield* spread(hall, size, grid, far); yield* spread(open, size, grid, far);
  for (let i = 0; i < cells.length; i++) { if (i % PIECE === 0) yield; deep[i] = Math.round(255 * (0.5 + (Math.min(far, Math.sqrt(open[i])) - Math.min(far, Math.sqrt(hall[i]))) / (2 * far))); }
  return deep;
}
/** Metres from the nearest 0, up to a wall's columns and not through them. */
function* onFoot(d: Float32Array, wall: Uint8Array, nx: number, nz: number, dx: number, dz: number): Generator<void, void> {
  let done = 0, todo: number[] = []; for (let i = 0; i < d.length; i++) if (d[i] === 0) todo.push(i);
  while (todo.length) {
    const next: number[] = [];
    for (const at of todo) {
      if (++done % 256 === 0) yield;
      if (wall[at] && d[at] > 0) continue;
      const i = at % nx, k = (at - i) / nx;
      for (let b = -1; b <= 1; b++) for (let a = -1; a <= 1; a++) {
        if (i + a < 0 || i + a >= nx || k + b < 0 || k + b >= nz || (a && b && (wall[at + a] || wall[at + b * nx]))) continue;   // no slipping through a corner
        const to = at + b * nx + a, far = d[at] + Math.hypot(a * dx, b * dz); if (far < d[to] - 1e-3) { d[to] = far; next.push(to); }
      }
    }
    todo = next;
  }
}

/** Pixels along a side of each of the six pictures; first six of the frame, then six of the panes, in rows of six. */
export const SEEN = 48;
/** The directions they look in, and what is up in them. */
export const LOOKS: readonly (readonly [number, number, number])[] = [[1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1], [0, 1, 0], [0, -1, 0]];
export const upFor = (n: number): readonly [number, number, number] => (n < 4 ? [0, 1, 0] : [0, 0, 1]);

/** GLSL, for the pass that sums those pictures up into two pixels: the frame's own colour times its share of all that is seen
 *  over the floor, with that share; and the share of the light behind the panes that comes through, times theirs. It is done
 *  on the card, as reading the pictures back would hold the page. Needs `ownColour`, which takes the page's tone off. */
export const SUM_SHELL_GLSL = /* glsl */`
float shellWeight( int n, float u, float v ) { return n == 4 || ( n < 4 && v >= 0.0 ) ? pow( 1.0 + u * u + v * v, -1.5 ) : 0.0; } // the floor's half is left out
void sumShell( sampler2D seen, out vec4 frame, out vec4 pane ) {
  float all = 0.0; frame = pane = vec4( 0.0 );
  for ( int n = 0; n < 5; n ++ ) for ( int j = 0; j < ${SEEN}; j ++ ) for ( int i = 0; i < ${SEEN}; i ++ ) {
    float w = shellWeight( n, ( float( i ) + 0.5 ) / ${(SEEN / 2).toFixed(1)} - 1.0, ( float( j ) + 0.5 ) / ${(SEEN / 2).toFixed(1)} - 1.0 );
    if ( w <= 0.0 ) continue;
    vec4 f = texelFetch( seen, ivec2( n * ${SEEN} + i, j ), 0 ), p = texelFetch( seen, ivec2( n * ${SEEN} + i, j + ${SEEN} ), 0 ); float cover = min( f.a, 1.0 );
    all += w; frame += w * cover * vec4( ownColour( f ), 1.0 ); pane.rgb += w * ( 1.0 - cover ) * mix( vec3( 1.0 ), ownColour( p ), min( p.a, 1.0 ) );
  }
  frame /= all; pane /= all;
}`;
type Glass = { thickness?: number; body?: number };
/** Thick coloured panes, each corner with its glass's metres in `_pane` and its colour (the record's `glass`): what they leave
 *  of light that comes through, and what glows in them of light that falls on them. Null: there are none, they are a film. */
export function thickPanes(meshes: readonly THREE.Mesh[], { thickness = 0, body = 0 }: Glass): { through: THREE.Color; glow: THREE.Color } | null {
  const through = new THREE.Color(0, 0, 0), glow = new THREE.Color(0, 0, 0), c = new THREE.Color(); let n = 0;
  if (thickness > 0) for (const { geometry: { attributes: { color, _pane: pane } }, material } of meshes) {
    if (!color || !pane) continue;
    const own = (material as THREE.MeshStandardMaterial).color;
    for (let i = 0, step = Math.max(1, Math.floor(color.count / 512)); i < color.count; i += step) {
      const way = (pane.getX(i) || thickness) / thickness, left = (v: number) => Math.max(v, 0.002) ** way;
      c.setRGB(left(color.getX(i) * own.r), left(color.getY(i) * own.g), left(color.getZ(i) * own.b)); through.add(c); n++;
      const deep = body * (Math.max(c.r, c.g, c.b) - Math.min(c.r, c.g, c.b));
      glow.r += deep * c.r ** 1.5; glow.g += deep * c.g ** 1.5; glow.b += deep * c.b ** 1.5;
    }
  }
  return n ? { through: through.multiplyScalar(0.92 / n), glow: glow.multiplyScalar(1 / n) } : null;
}
/** GLSL: the light a shell sends to a side that sees nothing but the shell, one colour channel of it. `frame`, `share`, `behind`:
 *  the shell's (above), `behind` being all that comes in through the panes; `ground`, what the floor sends up; `lamps`, what
 *  the lamps throw on the shell; all as light on a flat side. `sees`: the floor's part of what the shell looks at. */
export const HALL_GLSL = /* glsl */`
float hallLit( float frame, float share, float behind, float ground, float lamps, float sees ) {
  float back = frame + 0.09 * ( 1.0 - share ); // clean glass throws back a little, too
  return ( back * ( sees * ground + lamps ) + behind ) / ( 1.0 - back * ( 1.0 - sees ) );
}
// how much of the light that falls on the floor is the sun's and not the sky's
float sunShare( float sun, float sky ) { return sun > 0.0 ? sun / ( sun + sky ) : 0.0; }`;
/** How much of the panes a side of the shell itself sees, for all that the middle of the hall sees of them. The middle looks up at a roof of
 *  panes; a wall has clay beside, above and across from it, and what it sees of the sky through panes is little, near a door as elsewhere.
 *  Worked out by rays on a dome of ribs and thick panes: over the horizon 8 to 18 % of a wall's view is pane, at any height, and 63 % of the
 *  middle's. */
export const PANES_FROM_A_WALL = 0.25;
/** GLSL: the light such a side gets, from the numbers of `hallLit`. The rest of its view is shell, which the floor and the lamps light. */
export const WALL_GLSL = /* glsl */`
float wallLit( float frame, float share, float behind, float ground, float lamps, float sees ) {
  float clay = 1.0 - ${PANES_FROM_A_WALL} * ( 1.0 - share ), own = frame / max( share, 0.01 );
  return hallLit( own * clay, clay, ${PANES_FROM_A_WALL} * behind, ground, lamps, sees );
}`;
/** That part, for a cap of the hall's height over its floor. */
export const floorSeen = ({ floor, high }: Pick<HallPlan, 'floor' | 'high'>) => 1 / (1 + (high * high * Math.PI) / floor);
/** The mean over the panes of a dome of the sun's light on them; `up`: the sine of its height. */
export const onDome = (up: number) => Math.max(0, 1 + up) / 4;
/** And of what comes straight through them, the mean on the inside of the walls: what the floor doesn't get. All of it from a
 *  sun on the horizon, nothing from one overhead. */
export const onWalls = (up: number) => Math.max(0, 1 - Math.max(0, up)) / 4;
