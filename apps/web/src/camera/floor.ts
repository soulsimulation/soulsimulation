// #10938: who has the floor in an activity, whose turn it is, who performs, and which face of it shows something to read: read from what its
// kind's entry declares (docs/soul-actions/entry/activities.md) and the world's published links and fields. No kind is named here: a kind
// that declares none of it has no floor, and is filmed as before.
// - `roles.now.floor`: a role or a link of the entry, whose ends have the floor, or `{held: <link>}`, who has that thing in a hand;
// - `roles.<role>.turn` `{field, is}`: the role's members are on while the enum field says so (by default the role's own name);
// - `roles.<role>.part.while` `{field, is}`: the role's members all perform while the field says so;
// - `looks.shape.faces` with `shows`: a face that shows a field's words, and the field that says which page of them.
// Plain data in, plain data out. vite.config.ts puts `floorRule`'s answer into the page's shortened copy of an entry.

/** `signs`: `fields` are the numbers of the fields whose change is a new page; `at`, `w`, `h` in metres, `yaw` and `pitch` in radians, in the thing's frame. */
export type Sign = { fields: number[]; at: [number, number, number]; w: number; h: number; yaw: number; pitch: number };
type When = [field: string, is: string | number | boolean];
export type FloorRule = { now?: string | { held: string }; turns?: Record<string, When>; parts?: Record<string, When>; signs?: Sign[];
  /** The entry's roles: each the name of the link that makes a body a member. */ roles?: string[] };
type Json = Record<string, any>;
const obj = (v: unknown): Json => (v && typeof v === 'object' && !Array.isArray(v) ? v as Json : {});
const plainIs = (v: unknown): v is string | number | boolean => ['string', 'number', 'boolean'].includes(typeof v);

/** What an entry declares of a floor; undefined for one that declares none. (The page's copy of an entry holds the answer under `floor`, null where its roles declare none.) */
export function floorRule(entry: unknown): FloorRule | undefined {
  const e = obj(entry), out: FloorRule = {};
  if ('floor' in e) return (e.floor as FloorRule | null) ?? undefined;
  const { now, ...roles } = obj(e.roles), state = obj(e.state), floor = obj(now).floor;
  if (typeof floor === 'string') out.now = floor; else if (typeof obj(floor).held === 'string') out.now = { held: floor.held };
  for (const [name, r] of Object.entries(roles)) {
    const turn = obj(obj(r).turn), part = obj(obj(obj(r).part).while);
    if (typeof turn.field === 'string' && state[turn.field]) (out.turns ??= {})[name] = [turn.field, plainIs(turn.is) ? turn.is : name];
    if (typeof part.field === 'string' && state[part.field]) (out.parts ??= {})[name] = [part.field, plainIs(part.is) ? part.is : true];
  }
  if (!Object.keys(out).length) return undefined;
  out.roles = Object.keys(roles);
  for (const f of (Array.isArray(obj(obj(e.looks).shape).faces) ? e.looks.shape.faces : []) as Json[]) {
    const s = f?.shows, names = typeof s === 'string' ? [s] : [obj(s).field, obj(s).slide].filter((x) => typeof x === 'string');
    const fields = names.map((n) => state[n]?.n).filter((n) => typeof n === 'number');
    if (!fields.length || !Array.isArray(f.at) || f.at.length !== 3 || !(f.width > 0) || !(f.height > 0)) continue;
    const turn = (v: unknown) => (typeof v === 'number' ? v / 1000 * Math.PI / 180 : 0);
    (out.signs ??= []).push({ fields, at: f.at.map((v: number) => v / 1000) as Sign['at'], w: f.width / 1000, h: f.height / 1000, yaw: turn(f.yaw), pitch: turn(f.pitch) });
  }
  return out;
}

export type FloorMember = { body: string; role: string | null };
/** `holders`: who has the floor or whose turn it is, as bodies; `all`: who performs together now, in the order they came. `kept`: the entry has a floor
 *  or turns (so nobody holding it is a fact, not a gap). */
export type Floor = { holders: string[]; all: string[]; kept: boolean };

/** Who has it now. `state`: the activity's fields by name; `ends`: the bodies at the other end of its link of that name; `held`: the bodies that
 *  have the thing at the end of that link in a hand. */
export function floorNow(rule: FloorRule, state: Readonly<Record<string, unknown>>, members: readonly FloorMember[], ends: (link: string) => readonly string[], held: (link: string) => readonly string[]): Floor {
  const says = ([field, is]: When) => state[field] === is || (typeof is === 'number' && Number(state[field]) === is);
  const of = (when: Record<string, When> | undefined) => members.filter((m) => m.role !== null && when?.[m.role] && says(when[m.role])).map((m) => m.body);
  const { now } = rule;
  let holders: string[] = [];
  if (typeof now === 'object') holders = [...held(now.held)];
  else if (now !== undefined) { holders = members.filter((m) => m.role === now).map((m) => m.body); if (!holders.length) holders = [...ends(now)]; }
  if (!holders.length) holders = of(rule.turns);
  return { holders: [...new Set(holders)], all: of(rule.parts), kept: now !== undefined || !!rule.turns };
}
