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
/** The place with colours of its own that (x, z) lies in, or null. */
export function areaAt(areas: readonly OwnArea[], x: number, z: number): OwnArea | null {
  for (const a of areas) {
    if (x < a.box[0] || z < a.box[1] || x > a.box[2] || z > a.box[3]) continue;
    let within = false;
    for (let i = 0, j = a.ring.length - 1; i < a.ring.length; j = i++) {
      const [xi, zi] = a.ring[i], [xj, zj] = a.ring[j];
      if (zi > z !== zj > z && x < ((xj - xi) * (z - zi)) / (zj - zi) + xi) within = !within;
    }
    if (within) return a;
  }
  return null;
}
