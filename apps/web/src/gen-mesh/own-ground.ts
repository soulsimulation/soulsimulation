// A ground's own colours (#11569, `replica::mood` field 177: rows `[name, rgb]`), said in the name of its palette, so that
// whoever reads the ground's palette reads them too: `desert~~9c3b22~~` is the desert with its level ground in red. The
// four parts are low, base, high and rock; an empty one is the palette's own. After them come the places that have colours
// of their own, each `low.base.high.rock@x,z x,z x,z` with its outline in metres.
const PARTS = ['ground:low', 'ground:base', 'ground:high', 'ground:rock'];
type Colours = (string | undefined)[];
/** A place with colours of its own, and where it lies. */
export type OwnArea = { colours: Colours; ring: [number, number][]; box: [number, number, number, number] };

/** The four colours `rows` give, each `rrggbb` or '', or null when they give none. */
function hexes(rows: unknown): string[] | null {
  const given = new Map((Array.isArray(rows) ? rows : []).filter((r): r is [string, number] => Array.isArray(r) && typeof r[1] === 'number' && r[1] >= 0 && r[1] <= 0xffffff).map(([n, x]) => [n, Math.round(x)]));
  const own = PARTS.map((n) => given.get(n)?.toString(16).padStart(6, '0') ?? '');
  return own.some(Boolean) ? own : null;
}
const read = (own: string[]): Colours => own.map((c) => (/^[0-9a-f]{6}$/.test(c) ? `#${c}` : undefined));

/** `palette` with the colours `rows` give, or just `palette` when they give none. */
export function withColours(palette: string, rows: unknown): string {
  const own = hexes(rows);
  return own ? [palette, ...own].join('~') : palette;
}
/** The ground's name with the places on it that have colours of their own (outlines in mm); the same name when none has. */
export function withAreas(name: string, areas: Iterable<{ outline?: unknown; rows: unknown }>): string {
  const said: [number, string][] = [];
  for (const { outline, rows } of areas) {
    const own = hexes(rows), ring = Array.isArray(outline) && outline.length >= 3 ? (outline as number[][]) : null;
    if (!own || !ring) continue;
    const xs = ring.map((p) => p[0]), zs = ring.map((p) => p[1]);
    said.push([(Math.max(...xs) - Math.min(...xs)) * (Math.max(...zs) - Math.min(...zs)), `${own.join('.')}@${ring.map(([x, z]) => `${x / 1000},${z / 1000}`).join(' ')}`]);
  }
  if (!said.length) return name;
  said.sort((a, b) => a[0] - b[0] || (a[1] < b[1] ? -1 : 1)); // the smallest first: where two lie over each other it speaks
  return [name.includes('~') ? name : `${name}~~~~`, ...said.map(([, s]) => s)].join('~');
}
/** The white of laid snow. */
export const SNOW = '#f2f4f6';
const SNOW_ROWS = [['ground:base', parseInt(SNOW.slice(1), 16)]];
/** The colours a place gives the ground, as rows: its own; or snow's where snow is laid (by what its kind says it lays),
 *  since snow lies on the land around as well and not on one outline. */
export const placeRows = (own: unknown, laid?: { cover: string; palettes?: readonly string[] }): unknown => own ?? (laid?.cover === 'ground' && laid.palettes?.[0] === 'snow' ? SNOW_ROWS : undefined);
/** What the ground is made of, whatever its colours: the palette's name without them. */
export const madeOf = (palette: string | undefined): string | undefined => palette?.split('~', 1)[0];
/** The ground's name without the places on it. */
export function openOf(palette: string | undefined): string | undefined {
  const [made, ...own] = palette?.split('~') ?? [];
  return own.slice(0, 4).some(Boolean) ? [made, ...own.slice(0, 4)].join('~') : made;
}
/** The open ground's own colours: `#rrggbb` or undefined for low, base, high and rock; null when it has none. */
export function coloursOf(palette: string | undefined): Colours | null {
  const own = palette?.split('~').slice(1, 5) ?? [];
  return own.length === 4 && own.some(Boolean) ? read(own) : null;
}
/** So far a place's own colours run out into the ground around it, metres; the first of them whole, since the land's
 *  corners are 2 m apart and a kerb seldom stands on the outline itself. */
export const RUN_M = 4;
const WHOLE_M = 2;
const AREAS = new Map<string, OwnArea[]>();
/** The places with colours of their own, the smallest first. */
export function areasOf(palette: string | undefined): OwnArea[] {
  if (!palette?.includes('@')) return [];
  let areas = AREAS.get(palette);
  if (!areas) {
    if (AREAS.size > 15) AREAS.clear();
    AREAS.set(palette, areas = palette.split('~').slice(5).map((s) => {
      const [own, at] = s.split('@'), ring = at.split(' ').map((p) => p.split(',').map(Number) as [number, number]);
      const xs = ring.map((p) => p[0]), zs = ring.map((p) => p[1]);
      return { colours: read(own.split('.')), ring, box: [Math.min(...xs), Math.min(...zs), Math.max(...xs), Math.max(...zs)] };
    }));
  }
  return areas;
}
/** How far (x, z) is from `a`, metres: 0 inside its outline and on it, `RUN_M` where its colours do not reach. */
function awayFrom(a: OwnArea, x: number, z: number): number {
  if (x < a.box[0] - RUN_M || z < a.box[1] - RUN_M || x > a.box[2] + RUN_M || z > a.box[3] + RUN_M) return RUN_M;
  let within = false, away = RUN_M;
  for (let i = 0, j = a.ring.length - 1; i < a.ring.length; j = i++) {
    const [xi, zi] = a.ring[i], [xj, zj] = a.ring[j], dx = xj - xi, dz = zj - zi;
    if (zi > z !== zj > z && x < (dx * (z - zi)) / dz + xi) within = !within;
    const t = Math.max(0, Math.min(1, ((x - xi) * dx + (z - zi) * dz) / (dx * dx + dz * dz || 1)));
    away = Math.min(away, Math.hypot(x - xi - dx * t, z - zi - dz * t));
  }
  return within || away < 1e-3 ? 0 : away;
}
/** How much of `a`'s colours (x, z) wears: all of them up to its outline and a little beyond, then less and less. */
export function shareOf(a: OwnArea, x: number, z: number): number {
  const t = Math.max(0, Math.min(1, (RUN_M - awayFrom(a, x, z)) / (RUN_M - WHOLE_M)));
  return t * t * (3 - 2 * t);
}
/** How much of places' own colours the ground at (x, z) wears, 0 to 1; null where `palette` has no such place. */
export function ownShare(palette: string | undefined): ((x: number, z: number) => number) | null {
  const areas = areasOf(palette);
  return areas.length ? (x, z) => 1 - areas.reduce((left, a) => left * (1 - shareOf(a, x, z)), 1) : null;
}
/** The place with colours of its own that (x, z) lies in, or null. */
export const areaAt = (areas: readonly OwnArea[], x: number, z: number): OwnArea | null => areas.find((a) => awayFrom(a, x, z) === 0) ?? null;
/** Does the better part of `poly` lie in places with colours of their own? */
export function mostlyOwn(areas: readonly OwnArea[], poly: readonly [number, number][]): boolean {
  const all = { colours: [], ring: poly as [number, number][], box: [Math.min(...poly.map((p) => p[0])), Math.min(...poly.map((p) => p[1])), Math.max(...poly.map((p) => p[0])), Math.max(...poly.map((p) => p[1]))] } as OwnArea, [x0, z0, x1, z1] = all.box, N = 12;
  let of = 0, own = 0;
  for (let i = 0; i < N * N; i++) {
    const x = x0 + ((x1 - x0) * ((i % N) + 0.5)) / N, z = z0 + ((z1 - z0) * (Math.floor(i / N) + 0.5)) / N;
    if (shareOf(all, x, z) === 1) { of++; if (areaAt(areas, x, z)) own++; }
  }
  return own * 2 > of;
}
