#!/usr/bin/env node
// The entry format (Soul Actions SA-F1, #2842): one kind as data, written for Engine v2 and validated here.
// Page: docs/soul-actions/entry-format.md. Nothing in the running server reads this yet.
//
//   node tools/entry/format.mjs content/kinds            validate every entry under a folder (or named files)
//
// Prints one JSON line per file: its kind, its provisional reference `namespace:name@prov-1220<sha-256>`, and any
// errors, each naming the path of the field at fault. Exits 1 if any entry is refused.
import { isMain } from '../lib/is-main.mjs';
import {FULL, ownMovesWrong} from './own-moves.mjs';
import {createHash} from 'node:crypto';
import {readFileSync, readdirSync, statSync} from 'node:fs';
import {join} from 'node:path';
import {fileURLToPath} from 'node:url';

export const FORMAT = 'souls-entry/1';

/** Every section has a number, so a section can be added without moving the others. Sections 1 to 19 are the kind's
 *  meaning and are covered by its hash; sections 20 and up sit beside it under their own hash (contract T3, #2640).
 *  Section 10 is Engine v2 T3's table of referenced kinds, written by the encoder, never in a file. */
export const SECTIONS = Object.freeze({format: 0, kind: 1, owner: 2, state: 3, links: 4, points: 5, slots: 6, geometry: 7, forms: 8, closed: 9, children: 11, roams: 12, vehicle: 13, ride: 14, stock: 15, areas: 16, roles: 17, motion: 18, loose: 19,
  looks: 20, text: 21, card: 22, howtos: 23, building: 24, ground: 25, crew: 26, moves: 27, reactions: 28, in_water: 29});
export const BESIDE_FROM = 20;
/** The key naming the short file an entry is written from (#6478): no section, never hashed. */
export const FROM = 'from';
/** What a kind is the kind of: a thing, a body's family, or a kind of ground or place (Engine v2 E21, #2791). */
export const OWNERS = Object.freeze(['thing', 'family', 'place']);
export const FIELD_TYPES = Object.freeze(['bool', 'enum', 'int', 'duration', 'text', 'list', 'schedule', 'timed']);
/** A timed value (SA-F5a, #2845): a value that changes with time, stored as three whole numbers: `value` (in the field's
 *  unit), `per_s` (the rate, in that unit per second) and `set_us` (the world time it was set). */
export const TIMED_KEYS = Object.freeze(['value', 'per_s', 'set_us']);
/** A schedule is data a kind publishes (SA-F16, #2854): a bounded list of times a client reads and plans from. The world
 *  never waits for one and never reminds a mind of one. A `once` entry runs between two world times; a `weekly` entry
 *  repeats on named days between two local times of day (the clock of the place the thing stands in). */
export const SCHEDULE_REPEATS = Object.freeze(['once', 'weekly']);
export const WEEKDAYS = Object.freeze(['mon', 'tue', 'wed', 'thu', 'fri', 'sat', 'sun']);
export const DAY_US = 86_400_000_000;
/** What a form never carries: a start time or a wait for a condition. When to act is the agent's client's business. */
const WHEN_KEY = /^(?:at|at_us|time|date|day|days|weekday|start|start_us|starts_at|from_us|to_us|until|until_us|deadline|not_before|schedule|repeat|when|while|unless|if|condition|wait_for|wait_until)$/;
const WHEN_NAME = /^(?:time|clock|date|weekday|after|before|until|schedule|at_time|open_now|wait_until|wait_for|wait_for_time|wait_for_condition)$/;
const WHEN_REASON = 'a form carries no start time and waits for no condition; when to act is the agent\'s own business, so the kind publishes a schedule field and the client reads it';
/** A list's record holds small values only: no text and no id, so a Soul cannot be inside one (SA-F6a, #2846). */
export const RECORD_TYPES = Object.freeze(['bool', 'enum', 'int', 'duration']);
/** The largest bound a list may declare: it is set whole on every change, so it stays in tens (Engine v2 F11, #2774). */
export const LIST_MOST = 100;
export const RECORD_FIELDS_MOST = 8;
/** A card names at most this many of its kind's parts (#6449). */
export const CARD_PARTS_MOST = 12;
/** Whole-number units for an `int` field; a rate is `<unit>/s`. Durations are their own type, in microseconds. */
export const UNITS = Object.freeze(['count', 'mm', 'g', 'mg', 'mC', 'permille']);
/** The audience rules a field may declare: the one closed list (SA-F8, #2849). A rule names a link type, never a Soul;
 *  each resolves to a set of principals when a value is written (contract T8, #2662). `everyone`; `owner` (the
 *  thing's owner); `linked` (whoever is linked to this thing by the named link of this kind: its members, the Soul
 *  whose turn it is); `creator` (the world's creator). Written `{"rule": "everyone"}` or `{"rule": "linked", "link": "<name>"}`. */
export const AUDIENCE_RULES = Object.freeze(['everyone', 'owner', 'linked', 'creator']);
/** What may be at a link's `from` end: a Soul, a body, a thing, or a kind named `namespace:name`. The other end is the
 *  kind that declares the link; links are found from either end (contract T2, #2641). */
/** `place`: a node whose kind is a place (owner `place`), such as the place a thing stands in; a `state` need reads its
 *  fields through the link, never from the tree (contract T2: a parent means lifetime and frame only). */
export const LINK_ENDS = Object.freeze(['soul', 'body', 'thing', 'place']);
/** `joint`: a connector, where a part joins another (Engine v2 B17, #3338): its own `connector` kind and the kind it `mates` with.
 *  `hand_over`: where one apart from a load's crew takes it over on its way (#9142); its crew never holds it there. */
export const POINT_ROLES = Object.freeze(['stand', 'grip', 'hand_over', 'contact', 'outlet', 'joint']);
export const SLOT_ADMITS = Object.freeze(['body', 'thing']);
/** A row's ends: the first and the last place of a row of slots, found by `place` (SA-D3, #2855). */
export const ROW_ENDS = Object.freeze(['first', 'last']);
/** How far outside the thing's bounds a point may lie, in millimetres. A grip, a button or a spout may stand a little proud of
 *  the box (a handle, a lip); a place to stand is by the thing, within a body's reach of it. The frame is the thing's own:
 *  the origin at the centre of its footprint on the ground, x right, y up, z to the front; `bounds_mm` is [width, height,
 *  depth], so x runs from -width/2 to width/2, y from 0 to height, z from -depth/2 to depth/2. */
export const POINT_MARGIN_MM = 100;
/** #12041: what a hand of whoever plays the thing does at a `contact` point (`plays`). The page draws by it; the world does not read it. */
export const PLAYS = Object.freeze(['press', 'pluck', 'hold', 'strike', 'beat']);
/** How high the shoulders of a standard body are over its feet and over what it sits on, and how far from the middle between them a hand gets, a stick in it too, mm. */
const SHOULDERS_MM = { stand: 1340, sit: 500 }, PLAYS_WITHIN_MM = 750, STICK_MM = 250;
export const STAND_MARGIN_MM = 2000;
export const POSTURES = Object.freeze(['sit', 'lie']);
export const WHO = Object.freeze(['anyone', 'holder', 'world']);
export const STARTS = Object.freeze(['act', 'timer']);
/** `field` and `value` are choices from a closed list the form declares (`of`): which of its own state fields a `set` or a
 *  need names, and which value it writes or compares with. A form never writes a field it does not name. `placement`: one of
 *  the placement words (packages/form-rules/placements.json), chosen when the form is done. */
export const ARG_TYPES = Object.freeze(['slot', 'part', 'thing', 'text', 'duration', 'count', 'field', 'value', 'placement']);
export const CHOICE_TYPES = Object.freeze(['field', 'value']);
/** An argument that is a whole number, zero or more. */
export const NUMBER_TYPES = Object.freeze(['count', 'duration']);
/** A described target: one closed list with Engine v2 E2 (#2709): a candidate set, an anchor, an order and a rank;
 *  optional `kind` and `has` (a state field the thing must have, #8585) narrow the set. */
export const SELECT = Object.freeze({of: ['things', 'free_slots'], in: ['this', 'here', 'parent', 'held'], anchor: ['me', 'this'], order: ['nearest', 'furthest']});
/** The closed lists. Each grows only with the task that first needs a new member. */
/** `sum`: the sum of two or more int fields of this kind, such as a well whose portions are kept in two fields. `any`: at
 *  least one of two or more fields of this kind is `not` a value, such as sand that is not yet smooth everywhere. `moves`: the
 *  thing argument moves the way the form moves it (`carry` or `push`), by its kind's section 18. */
export const NEEDS = Object.freeze(['state', 'slot_free', 'within_reach', 'held_by_actor', 'not_in_hand', 'hand', 'linked', 'unlinked', 'most_per', 'room', 'enough', 'sum', 'any', 'moves']);
/** Which of a thing's ties a `linked` or `unlinked` need counts (#9211): those it made itself, or those made to it. */
export const SIDES = Object.freeze(['own', 'other']);
/** The scopes a link's `most_per` may be counted in: `parent`, the things of this kind under one parent (one board). */
export const PER = Object.freeze(['parent']);
export const MOVED_BY = Object.freeze(['carry', 'push']);
/** `settle`: a body takes a ground posture where it stands, with no slot (SA-G3, #2875). */
export const STEPS = Object.freeze(['walk_to', 'sit', 'rise', 'move', 'take', 'put', 'use_held', 'wait', 'settle']);
/** `add` moves an int field by a whole number, as far as its bounds let it (#11548); `transfer` moves an amount between two int fields of one name (SA-F2b, #2844), or between two fields of one thing
 *  (`into_field`); `draw` is an outcome nobody chose,
 *  from a weighted table the world draws from (SA-F13, #2852); `offer` makes the actor's own give of what it holds to
 *  whoever holds a role (#10932): it changes nothing, each of them takes it by a yes of its own. */
export const CHANGES = Object.freeze(['set', 'add', 'reparent', 'link', 'unlink', 'create', 'remove', 'timer', 'transfer', 'draw', 'offer']);
/** An activity's roles (SA-G1a, #2872; Engine v2 B5, #2724): how much a role is needed, and where its members may be. */
export const ROLE_NEEDS = Object.freeze(['required', 'replaceable', 'optional']);
export const PLACES_IN = Object.freeze(['this', 'here']);
/** The link a body declares to its Soul (SA-F7a, #2848), so who-may can match a Soul to the body that acts. */
export const SOUL_LINK = 'soul';
export const SUBJECTS = Object.freeze(['actor', 'this']);
/** A vehicle (SA-F14, #2884) declares what Engine v2 needs to let a Soul drive it, never how it moves: a drive seat, a speed,
 *  its size (the bounds) and the kind of ground it may cross. Ground is whole kinds: `level` (no doors, stairs or ladders)
 *  or `deep_water` (deep enough to swim in), and for a ride `air` (above the ground, on a cable or a balloon's flight: a rider
 *  gets on and off only at its stops). A ride is a set trip between stops that nobody steers (a sail). */
export const VEHICLE_GROUNDS = Object.freeze(['level', 'deep_water', 'air']);
/** The fastest any of them goes, mm a second (108 km an hour), and the widest circle one turns on, mm, as the engine takes
 *  them at most (`sim::courses::driven`, `FASTEST` and `WIDEST`). */
export const FASTEST_MM_S = 30_000;
export const WIDEST_TURN_MM = 1_000_000;
/** Where a rider may step off: ground to stand on, water to swim in, or somewhere neither holds. */
export const SPOTS = Object.freeze(['level', 'shallow', 'deep_water', 'door', 'stairs', 'ladder', 'blocked']);
export const SPOTS_STAND = Object.freeze(['level', 'shallow']);
export const SPOTS_SWIM = Object.freeze(['deep_water']);
/** The code hatch (SA-F9, #2850): a form may name one pure function by the hash of its WASM module (Engine v2 F8, #2823; T9,
 *  #2663), with the state it reads and a step limit. It is metered, has no clock, randomness or float, and cannot reach a thing
 *  it did not declare. No code lives in an entry; only the name, the reads and the limit. The kind's hash covers all three. */
export const HATCH_KEYS = Object.freeze(['module', 'reads', 'steps_most', 'answers', 'why']);
export const HATCH_MODULE = /^prov-1220[0-9a-f]{64}$/;
export const HATCH_READS_MOST = 16;
export const HATCH_STEPS_MOST = 1_000_000;
export const HATCH_ARGS = Object.freeze(['count', 'duration']);
export const HATCH_FIELDS = Object.freeze(['bool', 'enum', 'int', 'duration', 'timed', 'list']);

const IDENT = /^[a-z][a-z0-9_]*$/;
const KIND = /^[a-z][a-z0-9-]*:[a-z][a-z0-9_]*$/;
/** Today's Soul ids (`s_ana`, `sim_…`) and any UUID: a Soul is never named inside a field (a relation is a link). */
const SOUL_ID = /^(?:s|sim|soul)_[a-z0-9]|^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;
const ID_TYPES = new Set(['soul', 'body', 'id', 'node', 'ref', 'thing']);
/** `ticks`, `duration_ticks`, `tick_rate`: a word, not a substring (a ticket or a stick is fine). */
const TICK = /(?:^|[_\W])[Tt]icks?(?:$|[_\W])|[a-z]Ticks?\b/;
const isObj = v => v !== null && typeof v === 'object' && !Array.isArray(v);
const isInt = v => Number.isSafeInteger(v);

// Match the native point reader; authoring numbers also retain the format's safe-integer rule.
function handOffsets(pair) {
  if (!Array.isArray(pair) || pair.length !== 2 || !pair.every(v => Array.isArray(v) && v.length === 3)) return false;
  const coordinate = n => isInt(n) && BigInt(n) * 1000n >= -(1n << 63n) && BigInt(n) * 1000n < (1n << 63n);
  return pair.every(v => v.every(coordinate)) && pair[0].every((n, axis) => n === -pair[1][axis]);
}

/** Parse an entry's text. JSON.parse would turn `1.0` into 1, so the source of every number is read too. */
export function parseEntry(text) {
  const errors = [];
  let entry;
  try {
    entry = JSON.parse(text, function (key, value, context) {
      if (typeof value === 'number' && context?.source !== undefined && /[.eE]/.test(context.source)) errors.push({path: key, reason: `a floating-point number (${context.source}); write a whole number in stated units`});
      return value;
    });
  } catch (e) { return {entry: undefined, errors: [{path: '', reason: `not JSON: ${e.message}`}]}; }
  return {entry, errors};
}

/** Validate one entry. Returns a list of `{path, reason}`; an empty list means it is accepted. */
/** How near the line a body's feet take a line's grip may not be, mm (replica::kinds::defined `GRIP_CLEAR_MM`, #7525). */
export const GRIP_CLEAR_MM = 150;
// The most a length, a speed and a time of a kind are (#10440), as the world has them (`replica::kinds::defined`): 100 km,
// 1 km for a length of the thing itself (one in OWN_SECTIONS), 100 m/s, a year; a wait in a step, and what is said in ms or s, a day. A number's name says its unit.
// packages/form-rules/cases/words/numbers.json lists which name has which range, and both sides are tested against it.
export const LENGTH_MOST_MM = 100_000_000, OWN_LENGTH_MOST_MM = 1_000_000, SPEED_MOST_MM_S = 100_000, TIME_MOST_US = 31_536_000_000_000, DAY_S = 86_400;
export const OWN_SECTIONS = ['geometry', 'points', 'slots', 'areas', 'crew'];
// #10471: the lengths of a drawn shape (`looks.shape`), whole mm whose names don't say so, and its stretch in permille.
export const DRAWN_LENGTHS = ['at', 'size', 'r', 'r2', 'h', 'round', 'profile', 'path', 'polygon', 'holes', 'top', 'p', 'pivot', 'width', 'height', 'depth', 'first', 'column', 'row', 'w'];
export const DRAWN_SCALE_MOST = 10_000;
/** The part of an entry that what is named `key` is in, given the part around it: as `Under::named` in the world. */
export const partOf = (part, key) => part === 'whole' ? (OWN_SECTIONS.includes(key) ? 'own' : key === 'looks' ? 'looks' : 'other')
  : part === 'looks' ? (key === 'shape' ? 'drawn' : 'other') : part;
export const mostOf = (key, step, part = 'other') =>
  ['set_us', 'from_us', 'to_us'].includes(key) ? [Number.MAX_SAFE_INTEGER, 'a whole number']
    : key === 'us' && step ? [DAY_S * 1_000_000, 'a wait of a day at most']
    : ['lasts_s', 'for_s'].includes(key) ? [DAY_S, 'a time of a day at most']
    : key.endsWith('_mm_s') ? [SPEED_MOST_MM_S, 'a speed of 100 m/s at most']
    : part === 'drawn' && key === 'scale' ? [DRAWN_SCALE_MOST, 'a stretch of ten times at most']
    : (part === 'own' && key.endsWith('_mm')) || (part === 'drawn' && DRAWN_LENGTHS.includes(key)) ? [OWN_LENGTH_MOST_MM, 'a length of 1 km at most']
    : key.endsWith('_mm') ? [LENGTH_MOST_MM, 'a length of 100 km at most']
    : key === 'us' || key.endsWith('_us') ? [TIME_MOST_US, 'a time of a year at most']
    : key.endsWith('_ms') ? [DAY_S * 1_000, 'a time of a day at most']
    : [Number.MAX_SAFE_INTEGER, 'a whole number'];
/** The least: as far below 0, but for how far off somebody or something may be, 1 mm or more. */
export const leastOf = (key, step, part = 'other') => key === 'within_mm' ? 1 : -mostOf(key, step, part)[0];
/** The most places one slot for things has, the most in all of them, and the most walk boxes: replica::kinds::defined's. */
export const SLOT_PLACES_MOST = 64, PLACES_MOST = 256, SOLIDS_MOST = 64;
/** The most roles an activity has, and the most letters of a role's name (#10932): replica::kinds::defined's. */
export const ROLES_MOST = 12, ROLE_NAME_MOST = 32;
/** A standard body's hand band over its feet and its reach across to a grip, mm (`GRIP_BAND_MM`, `GRIP_REACH_MM`). */
export const GRIP_BAND_MM = [600, 1400], GRIP_REACH_MM = 500;

/** The distance from point `q` to the segment `a` to `b`, mm. */
function segmentDistance(q, a, b) {
  const u = [0, 1, 2].map(i => b[i] - a[i]), v = [0, 1, 2].map(i => q[i] - a[i]);
  const uu = u.reduce((t, x) => t + x * x, 0), t = uu === 0 ? 0 : Math.max(0, Math.min(1, u.reduce((s, x, i) => s + x * v[i], 0) / uu));
  return Math.hypot(...[0, 1, 2].map(i => v[i] - u[i] * t));
}

/** #8654: a face that draws a live board from a template (`shows: {"board": {...}}`): whose turn it is, rows of words
 *  and number, a list of a link's holders. It reads only fields and links of this entry whose audience is everyone, so
 *  what is kept from some (a hand of cards) can never be drawn; its words are keys of the text table. */
function board(b, p, state, links, text, err) {
  if (!isObj(b)) return err(p, 'a board is an object: {"turn", "idle", "rows", "list"}');
  only(b, ['turn', 'idle', 'rows', 'list'], p, err);
  const words = (k, at) => { if (!(typeof k === 'string' && typeof text[k] === 'string')) err(at, 'kind.board-no-words: names an entry of the text table'); };
  const open = (x, at, what) => { if (isObj(x) && x.audience?.rule !== 'everyone') err(at, `kind.board-not-public: ${what} is not for everyone; a board is seen by all who see its face, so it draws only what everyone may read`); };
  const link = (name, at) => { const l = typeof name === 'string' ? links[name] : undefined; if (!isObj(l)) err(at, 'kind.board-no-link: names a link of this entry'); else open(l, at, `link "${name}"`); return isObj(l) ? l : null; };
  const field = (name, at) => { const f = typeof name === 'string' ? state[name] : undefined; if (!isObj(f)) err(at, 'kind.board-no-field: names a field of this entry\'s state'); else open(f, at, `field "${name}"`); return isObj(f) ? f : null; };
  if (isObj(state.board)) err(p, 'kind.board-field-name: a field named "board" and a board would share one name where a display follows them; name the field otherwise');
  if (!('turn' in b) && !('rows' in b) && !('list' in b)) err(p, 'kind.board-empty: a board draws a turn, rows or a list');
  if ('idle' in b) words(b.idle, `${p}.idle`);
  if ('turn' in b) {
    const t = b.turn, at = `${p}.turn`;
    if (!isObj(t)) err(at, 'a turn is an object: {"link" or "field", "says", "while"}');
    else {
      only(t, ['link', 'field', 'says', 'while'], at, err);
      words(t.says, `${at}.says`);
      if (typeof text[t.says] === 'string' && !text[t.says].includes('{name}')) err(`${at}.says`, 'kind.board-turn-no-name: the words hold {name}, where the holder\'s name goes');
      if (('link' in t) === ('field' in t)) err(at, 'one of link (a link of most 1: its holder has the turn) or field (an enum whose values name such links)');
      const one = (name, where) => { const l = link(name, where); if (l && l.most !== 1) err(where, `kind.board-turn-many: link "${name}" takes ${l.most}; a turn has one holder (most 1)`); };
      if ('link' in t) one(t.link, `${at}.link`);
      if ('field' in t) {
        const f = field(t.field, `${at}.field`);
        if (f && !(f.type === 'enum' && Array.isArray(f.values) && f.values.every(v => isObj(links[v])))) err(`${at}.field`, `kind.board-turn-not-links: "${t.field}" is an enum whose every value names a link of this entry (the side to move)`);
        else if (f) f.values.forEach(v => one(v, `${at}.field`));
      }
      if ('while' in t) {
        if (!isObj(t.while)) err(`${at}.while`, '{"field": <enum field>, "is": <value>}: the turn is drawn only then');
        else { only(t.while, ['field', 'is'], `${at}.while`, err); const f = field(t.while.field, `${at}.while.field`); if (f && !(f.type === 'enum' && f.values?.includes(t.while.is))) err(`${at}.while.is`, 'a value of that enum field'); }
      }
    }
  }
  if ('rows' in b) {
    if (!(Array.isArray(b.rows) && b.rows.length >= 1 && b.rows.length <= 4)) err(`${p}.rows`, 'one to four rows, each {"says", "field"}');
    else b.rows.forEach((r, i) => {
      const at = `${p}.rows.${i}`;
      if (!isObj(r)) return err(at, 'a row is {"says", "field"}');
      only(r, ['says', 'field'], at, err); words(r.says, `${at}.says`);
      const f = field(r.field, `${at}.field`);
      if (f && f.type !== 'int') err(`${at}.field`, `kind.board-row-not-number: "${r.field}" is ${f.type}; a row shows an int field`);
    });
  }
  if ('list' in b) {
    const at = `${p}.list`;
    if (!isObj(b.list)) err(at, 'a list is {"says", "link"}');
    else { only(b.list, ['says', 'link'], at, err); words(b.list.says, `${at}.says`); link(b.list.link, `${at}.link`); }
  }
}

/** #9130: `looks.shape.faces`, each a flat face that shows words. `shows` is one of the entry's own text fields, or
 *  `{"link", "field", "else"}`: text field `field` of the thing at the end of this thing's own link `link` (a display
 *  that follows a source), and, while it follows nothing, its own text field `else`. Nothing is copied: the words are
 *  kept once, on the source, and who changes them is the source's forms. A display's own words are never written
 *  while it follows: each form that sets `else` to words needs the link unlinked, so a viewer the source is hidden
 *  from (who is shown no link) sees the face off, never old words. */
function faces(entry, state, links, forms, err) {
  const list = entry.looks?.shape?.faces;
  if (list === undefined) return;
  if (!Array.isArray(list)) return err('looks.shape.faces', 'a list of faces');
  const own = (name, at) => {
    if (!(typeof name === 'string' && isObj(state[name]))) err(at, 'kind.face-no-field: names a text field of this entry\'s state');
    else if (state[name].type !== 'text') err(at, `kind.face-field-not-text: "${name}" is ${state[name].type}; a face shows a text field`);
  };
  list.forEach((f, i) => {
    const p = `looks.shape.faces.${i}`;
    if (!isObj(f)) return err(p, 'a face is an object');
    const s = f.shows;
    if (typeof s === 'string') return own(s, `${p}.shows`);
    if (!isObj(s)) return err(`${p}.shows`, 'a text field of this entry, {"field", "slide"}: one slide of a deck it holds, or {"link", "field"}: a text field of the thing its link names');
    // #8654: a live board. An entry has one board: a second face (its other side) shows the same one.
    if ('board' in s) {
      only(s, ['board'], `${p}.shows`, err);
      if (list.some((g, j) => j < i && isObj(g?.shows) && 'board' in g.shows && JSON.stringify(g.shows.board) !== JSON.stringify(s.board))) return err(`${p}.shows`, 'kind.board-differs: an entry has one board; every face that shows it gives the same board');
      return board(s.board, `${p}.shows.board`, state, links, isObj(entry.text) ? entry.text : {}, err);
    }
    // #9129: a deck. The text field holds the slides in order, a line `---` between them; the int field says which is
    // shown (1 the first; 0 or 1 of a text without that line shows it whole). A face that follows this field on
    // this thing (#9130) draws the same slide: which slide is the source's fact, never the display's.
    if (!('link' in s)) {
      only(s, ['field', 'slide'], `${p}.shows`, err);
      own(s.field, `${p}.shows.field`);
      const n = typeof s.slide === 'string' ? state[s.slide] : undefined;
      if (!isObj(n)) err(`${p}.shows.slide`, 'kind.face-no-slide-field: names an int field of this entry\'s state: which slide of the deck is shown');
      else if (n.type !== 'int' || n.unit !== 'count' || n.min !== 0) err(`${p}.shows.slide`, `kind.face-slide-not-count: "${s.slide}" is the number of the slide shown: an int in unit count with a min of 0`);
      else if (isObj(state[s.field]) && JSON.stringify(n.audience) !== JSON.stringify(state[s.field].audience)) err(`${p}.shows.slide`, `kind.face-slide-audience: "${s.slide}" is for the same audience as "${s.field}": who reads the deck reads which slide is shown`);
      list.forEach((g, j) => { if (j < i && isObj(g?.shows) && !('link' in g.shows) && g.shows.field === s.field && g.shows.slide !== s.slide) err(`${p}.shows.slide`, `kind.face-slide-differs: face ${j} shows "${s.field}" by "${g.shows.slide}"; a deck has one slide shown`); });
      return;
    }
    only(s, ['link', 'field', 'else'], `${p}.shows`, err);
    const l = typeof s.link === 'string' ? links[s.link] : undefined;
    if (!isObj(l)) err(`${p}.shows.link`, 'kind.face-no-link: names a link of this entry (from "thing", most 1, for everyone): the thing whose field the face shows');
    else {
      if (l.from !== 'thing') err(`${p}.shows.link`, `kind.face-link-not-thing: link "${s.link}" is from ${l.from}; a face follows a thing`);
      if (l.most !== 1) err(`${p}.shows.link`, `kind.face-link-many: link "${s.link}" takes ${l.most}; a face follows one thing (most 1)`);
      if (l.audience?.rule !== 'everyone') err(`${p}.shows.link`, `kind.face-link-not-public: link "${s.link}" is not for everyone; what a face follows is seen by all who see the face`);
    }
    if (!(typeof s.field === 'string' && IDENT.test(s.field))) err(`${p}.shows.field`, 'names a text field of the followed thing\'s kind, lower_snake_case');
    if ('else' in s) {
      own(s.else, `${p}.shows.else`);
      for (const [name, form] of Object.entries(forms)) {
        if (!isObj(form) || !Array.isArray(form.effects)) continue;
        const writes = form.effects.some(e => isObj(e) && e.change === 'set' && e.field === s.else && e.to !== null);
        const free = Array.isArray(form.needs) && form.needs.some(n => isObj(n) && n.need === 'unlinked' && n.link === s.link && !('end' in n) && n.side !== 'other');
        if (writes && !free) err(`forms.${name}.needs`, `kind.face-own-while-linked: it writes "${s.else}", which a face shows only while link "${s.link}" is unlinked; add {"need": "unlinked", "link": "${s.link}"}`);
      }
    }
  });
}

/** The types of field a tie may clear (#9211): each holds one plain value, so each has a default to go back to. */
const CLEARED_TYPES = Object.freeze(['bool', 'enum', 'int', 'duration', 'text']);
/** #9211: a link's `clears`: the fields of this thing that go back to their defaults, in the same change, when it is tied
 *  to another by this link. Only the thing's own ties clear: one another thing makes to it changes nothing here. */
function clears(l, p, state, err) {
  if (l.from !== 'thing') err(p, `kind.clears-not-a-tie: only a link from a thing clears fields, where this thing is tied to another; this one is from ${l.from}`);
  if (!(Array.isArray(l.clears) && l.clears.length)) return err(p, 'a list of fields of this kind: those that go back to their defaults when it is tied by this link');
  l.clears.forEach((name, i) => {
    const at = `${p}.${i}`, f = typeof name === 'string' && Object.hasOwn(state, name) ? state[name] : undefined;
    if (!isObj(f)) return err(at, 'kind.clears-no-field: names a state field of this kind');
    if (l.clears.indexOf(name) !== i) err(at, `kind.clears-twice: "${name}" is named already`);
    if (!CLEARED_TYPES.includes(f.type)) err(at, `kind.clears-not-plain: "${name}" is ${f.type}; a tie clears a field of one plain value (${CLEARED_TYPES.join(', ')})`);
    if (f.audience?.rule !== 'everyone') err(at, `kind.clears-not-public: "${name}" is not for everyone; the tie and what it clears are one change, seen by all who see the thing`);
  });
}

/** `looks.gives_off`: steam, smoke, sparks or drops that come off the thing, a row each. The page draws them and leaves out a
 *  row it can't read (packages/form-rules/src/gives-off.ts has the same rules), so what is wrong is said here, by row. */
const GIVEN = {like: ['steam', 'smoke', 'sparks', 'drops'], most: 8,
  numbers: {amount: [0, 1000], glow: [0, 1000], size_mm: [1, 5000], spread_mm: [0, 20000], rise_mm_s: [-20000, 20000], lasts_ms: [100, 30000]},
  lists: {from: [3, -1e6, 1e6, 'the spot on the thing, [x, y, z] in whole mm'], over: [2, 0, 50000, '[x, z] in whole mm, 0 to 50000 each'],
    out_mm_s: [3, -20000, 20000, '[x, y, z] in whole mm a second, 20000 at most each way']},
  // how far outside the thing's size a spot may be, and how far one may go by its own speed, mm; how fast, how thrown and how long as usual
  near: 3000, far: 60000, usual: {steam: [260, 0, 2400], smoke: [420, 0, 10000], sparks: [0, 1800, 1100], drops: [0, 0, 1200]}};
function givesOff(entry, state, err) {
  const list = entry.looks?.gives_off, whole = (v, lo, hi) => Number.isSafeInteger(v) && v >= lo && v <= hi;
  if (list === undefined) return;
  if (!Array.isArray(list)) return err('looks.gives_off', 'a list of rows, each {"like", "from"} and what else is not as usual');
  if (list.length > GIVEN.most) err('looks.gives_off', `at most ${GIVEN.most} rows`);
  list.forEach((r, i) => {
    const p = `looks.gives_off.${i}`;
    if (!isObj(r)) return err(p, 'a row is an object');
    only(r, ['like', 'part', 'color', 'field', 'at', 'range', 'to', ...Object.keys(GIVEN.numbers), ...Object.keys(GIVEN.lists)], p, err);
    if (!GIVEN.like.includes(r.like)) err(`${p}.like`, `one of ${GIVEN.like.join(', ')}`);
    for (const [k, [n, lo, hi, what]] of Object.entries(GIVEN.lists)) if ((k === 'from' || r[k] !== undefined) && !(Array.isArray(r[k]) && r[k].length === n && r[k].every(v => whole(v, lo, hi)))) err(`${p}.${k}`, what);
    for (const [k, [lo, hi]] of Object.entries(GIVEN.numbers)) if (r[k] !== undefined && !whole(r[k], lo, hi)) err(`${p}.${k}`, `a whole number, ${lo} to ${hi}`);
    const wrongSoFar = () => !GIVEN.like.includes(r.like) || Object.entries(GIVEN.lists).some(([k, [n, lo, hi]]) => (k === 'from' || r[k] !== undefined) && !(Array.isArray(r[k]) && r[k].length === n && r[k].every(v => whole(v, lo, hi)))) || Object.entries(GIVEN.numbers).some(([k, [lo, hi]]) => r[k] !== undefined && !whole(r[k], lo, hi));
    if (!wrongSoFar()) {
      const [x, y, z] = r.from, [ox, oz] = r.over ?? [0, 0], size = entry.geometry?.bounds_mm, [rise, thrown, lasts] = GIVEN.usual[r.like];
      if (Array.isArray(size) && size.length === 3 && size.every(v => whole(v, 0, 1e9)) && (Math.abs(x) + ox / 2 > size[0] / 2 + GIVEN.near || Math.abs(z) + oz / 2 > size[2] / 2 + GIVEN.near || y < -GIVEN.near || y > size[1] + GIVEN.near)) err(`${p}.from`, `at most ${GIVEN.near} mm outside the thing's own size (geometry.bounds_mm), with what it comes off ("over")`);
      const secs = (r.lasts_ms ?? lasts) / 1000, goes = Math.abs(r.rise_mm_s ?? rise) * secs + (r.out_mm_s ? Math.hypot(...r.out_mm_s) : thrown) * (['sparks', 'drops'].includes(r.like) ? secs : Math.min(secs, 1 / 3));
      if (goes > GIVEN.far) err(`${p}.lasts_ms`, `one would go ${Math.round(goes / 1000)} m, ${GIVEN.far / 1000} at most: a shorter time, or less rise_mm_s or out_mm_s`);
    }
    if (r.color !== undefined && !/^#[0-9a-fA-F]{6}$/.test(r.color)) err(`${p}.color`, 'a colour, "#rrggbb"');
    if (r.part !== undefined && !(entry.looks.shape?.shapes ?? [{role: r.part}]).some(s => s?.role === r.part)) err(`${p}.part`, 'the role of one of the thing\'s shapes');
    if (r.field === undefined) { for (const k of ['at', 'range', 'to']) if (r[k] !== undefined) err(`${p}.${k}`, 'only with a field'); return; }
    const f = typeof r.field === 'string' && isObj(state[r.field]) ? state[r.field] : null;
    if (!f) return err(`${p}.field`, 'names a field of this entry\'s state');
    if (isObj(f.audience) && f.audience.rule !== 'everyone') err(`${p}.field`, `"${r.field}" is kept to some; what everyone sees follows a field for everyone`);
    if (r.amount !== undefined) err(`${p}.amount`, 'always the same, or by a field, not both');
    if ((r.at !== undefined) === (r.range !== undefined)) return err(p, 'a field needs "at" (an amount per value) or "range" and "to" (along a number), one of the two');
    if (r.at !== undefined) {
      const names = f.type === 'bool' ? ['true', 'false'] : f.type === 'enum' ? f.values ?? [] : null;
      if (!names) return err(`${p}.at`, `"${r.field}" is ${f.type}: a number goes by "range" and "to"`);
      if (!isObj(r.at)) return err(`${p}.at`, 'an amount per value, 0 to 1000');
      for (const [k, v] of Object.entries(r.at)) if (!names.includes(k) || !whole(v, 0, 1000)) err(`${p}.at.${k}`, names.includes(k) ? 'a whole number, 0 to 1000' : `one of ${names.join(', ')}`);
    } else {
      if (['bool', 'enum'].includes(f.type)) return err(`${p}.range`, `"${r.field}" is ${f.type}: an amount per value goes by "at"`);
      const pair = v => Array.isArray(v) && v.length === 2 && v.every(Number.isSafeInteger);
      if (!pair(r.range) || r.range[0] >= r.range[1]) err(`${p}.range`, 'two whole numbers of the field, the smaller first');
      if (!pair(r.to) || !r.to.every(v => whole(v, 0, 1000))) err(`${p}.to`, 'the amounts at both ends, 0 to 1000 each');
    }
  });
}

/** #9293: `looks.shape.laid`: the records of one of the entry's list fields, each drawn in a cell of a grid as its value says
 *  (a game's pieces on their board). `cell` and `look` name number fields of a record; the field is for everyone. */
function laid(entry, state, err) {
  const l = entry.looks?.shape?.laid, p = 'looks.shape.laid';
  if (l === undefined) return;
  if (!isObj(l)) return err(p, 'what is laid out is an object: {"field", "cell", "look", "columns", "first", "column", "row", "looks", "values"}');
  only(l, ['field', 'cell', 'look', 'columns', 'first', 'column', 'row', 'looks', 'values'], p, err);
  const f = typeof l.field === 'string' ? state[l.field] : undefined;
  if (!isObj(f) || f.type !== 'list') err(`${p}.field`, 'kind.laid-no-list: names a list field of this entry\'s state');
  else {
    if (f.audience?.rule !== 'everyone') err(`${p}.field`, `kind.laid-not-public: "${l.field}" is not for everyone; what is laid out is seen by all who see the thing`);
    for (const k of ['cell', 'look']) if (!(typeof l[k] === 'string' && f.of?.[l[k]]?.type === 'int')) err(`${p}.${k}`, `kind.laid-no-number: names an int of a record of "${l.field}"`);
  }
  if (!(Number.isInteger(l.columns) && l.columns >= 1 && l.columns <= 64)) err(`${p}.columns`, 'cells in a row, 1 to 64: cell n is column n mod it, row n / it');
  for (const k of ['first', 'column', 'row']) if (!(Array.isArray(l[k]) && l[k].length === 3 && l[k].every(Number.isInteger))) err(`${p}.${k}`, 'three whole millimetres: the middle of cell 0, the step to the next column, the step to the next row');
  const looks = isObj(l.looks) ? l.looks : {}, palette = isObj(entry.looks.shape.palette) ? entry.looks.shape.palette : {};
  if (!isObj(l.looks) || !Object.keys(looks).length) err(`${p}.looks`, 'the shapes of each look by name, from the middle of a cell');
  for (const [name, shapes] of Object.entries(looks)) if (!(Array.isArray(shapes) && shapes.length >= 1 && shapes.length <= 8 && shapes.every(s => isObj(s) && typeof s.kind === 'string' && Array.isArray(s.at) && s.at.length === 3 && !('role' in s) && !('when' in s)))) err(`${p}.looks.${name}`, 'one to eight shapes as in `shapes`, with no role and no when');
  if (!isObj(l.values) || !Object.keys(l.values).length) return err(`${p}.values`, 'what each number of `look` is drawn as: {"look", "tint", "yaw"}');
  for (const [n, v] of Object.entries(l.values)) {
    const at = `${p}.values.${n}`;
    if (!/^(0|[1-9]\d*)$/.test(n)) err(at, 'a whole number, as the record holds it');
    if (!isObj(v)) { err(at, '{"look", "tint", "yaw"}'); continue; }
    only(v, ['look', 'tint', 'yaw'], at, err);
    if (!(typeof v.look === 'string' && Object.hasOwn(looks, v.look))) err(`${at}.look`, 'kind.laid-no-look: names one of `looks`');
    if (!(typeof v.tint === 'string' && Object.hasOwn(palette, v.tint))) err(`${at}.tint`, 'kind.laid-no-tint: names a colour of the palette');
    if ('yaw' in v && !Number.isInteger(v.yaw)) err(`${at}.yaw`, 'whole millidegrees');
  }
}

export function validateEntry(entry) {
  const errors = [];
  const err = (path, reason) => errors.push({path, reason});
  if (!isObj(entry)) return [{path: '', reason: 'an entry is an object'}];
  scan(entry, '', err);
  for (const key of Object.keys(entry)) {
    if (key === 'hatch') err(key, 'a hatch is declared by the form that uses it, under its "hatch" key; there is no section of this name');
    else if (key === 'extends') err(key, 'a published kind is written out in full; it extends nothing');
    // #6478: an entry written by tools/entry/activity.mjs names its short file first. A comment, in no section and no hash.
    else if (key === FROM) { if (!(typeof entry.from === 'string' && /^content\/activities\/[a-z0-9_/-]+\.json$/.test(entry.from))) err(key, 'the short file this entry is written from, "content/activities/<name>.json"'); }
    else if (!(key in SECTIONS)) err(key, `unknown section "${key}"`);
  }
  if (entry.format !== FORMAT) err('format', `must be "${FORMAT}"`);
  if (typeof entry.kind !== 'string' || !KIND.test(entry.kind)) err('kind', 'must be "namespace:name" (the hash is computed, never written in the file)');
  if (!OWNERS.includes(entry.owner)) err('owner', `must be one of ${OWNERS.join(', ')}`);

  const state = section(entry, 'state', err), links = section(entry, 'links', err), points = section(entry, 'points', err);
  const slots = section(entry, 'slots', err), forms = section(entry, 'forms', err), text = section(entry, 'text', err);
  numbered(state, 'state', err);
  numbered(links, 'links', err);
  const closedNames = isObj(entry.closed) && Array.isArray(entry.closed.fields) ? entry.closed.fields : [];
  for (const [name, f] of Object.entries(state)) field(f, `state.${name}`, links, err, closedNames.includes(name));
  if (entry.closed !== undefined) closed(entry.closed, state, links, err);
  children(section(entry, 'children', err), err);
  stock(entry, err);
  areas(entry, err);
  roles(entry, err);
  motion(entry, err);
  ground(entry, err);
  roams(entry, err);
  inWater(entry, err);
  nowLine(entry, err);
  if (entry.vehicle !== undefined) vehicle(entry, err);
  if (entry.ride !== undefined) ride(entry, err);
  if (entry.vehicle !== undefined && entry.ride !== undefined) err('ride', 'a kind is a vehicle (steered) or a ride (a set trip), not both');
  let watchesRole = false;
  for (const [name, l] of Object.entries(links)) {
    const p = `links.${name}`;
    if (!isObj(l)) { err(p, 'a link type is an object'); continue; }
    only(l, ['n', 'from', 'most', 'most_per', 'per', 'within_mm', 'while_member', 'clears', 'audience'], p, err);
    if (!(LINK_ENDS.includes(l.from) || (typeof l.from === 'string' && KIND.test(l.from)))) err(`${p}.from`, `must be one of ${LINK_ENDS.join(', ')}, or a kind "namespace:name"`);
    if (l.most !== undefined && !(isInt(l.most) && l.most > 0)) err(`${p}.most`, 'how many may be linked at the from end to one of these, a whole number above zero');
    if (l.most_per !== undefined && !(isInt(l.most_per) && l.most_per > 0)) err(`${p}.most_per`, 'how many of these one from end may be linked to, a whole number above zero');
    // `per`: most_per counted among the things of this kind under one parent (one per Soul per guestbook), not world-wide.
    if (l.per !== undefined && !PER.includes(l.per)) err(`${p}.per`, `one of ${PER.join(', ')}: where most_per is counted`);
    else if (l.per !== undefined && l.most_per === undefined) err(`${p}.per`, 'scopes most_per; declare most_per too');
    if (l.within_mm !== undefined && !(isInt(l.within_mm) && l.within_mm > 0 && ['body', 'soul'].includes(l.from)
      && name !== 'owner' && l.audience?.rule === 'everyone'))
      err(`${p}.within_mm`, 'positive whole millimetres on a public body or Soul link other than owner');
    if (l.clears !== undefined) clears(l, `${p}.clears`, state, err);
    if (l.while_member !== undefined) {
      const w = l.while_member, at = p + '.while_member';
      if (!isObj(w)) err(at, 'names the roles and fields that keep a link with an activity');
      else {
        only(w, ['roles', 'lead'], at, err);
        if (!(l.within_mm && l.most === 1 && l.from === 'body' && l.audience?.rule === 'everyone'))
          err(at, 'requires one public body link with a distance');
        const role = n => typeof n === 'string' && /^[a-z][a-z0-9_]*$/.test(n);
        if (!(Array.isArray(w.roles) && w.roles.length && w.roles.every(role) && role(w.lead)))
          err(at, 'name the roles to follow and their lead');
        if (watchesRole || Object.values(state).some(f => f?.n === 165))
          err(at, 'only one link may follow a role and its entry must leave field 165 free');
        watchesRole = true;
      }
    }
    audience(l, p, links, err);
    if (name === SOUL_LINK && !(entry.owner === 'family' && l.from === 'soul' && l.most === 1)) err(p, 'the soul link is a body\'s link to its Soul: declared by a body\'s family (owner "family"), from "soul", most 1');
  }
  for (const [name, pt] of Object.entries(points)) {
    const p = `points.${name}`;
    if (!isObj(pt)) { err(p, 'a point is an object'); continue; }
    only(pt, ['role', 'at_mm', 'yaw_mdeg', 'connector', 'mates', 'brace', 'hand_offsets_mm', 'part', 'plays'], p, err);
    if (pt.plays !== undefined && !(pt.role === 'contact' && PLAYS.includes(pt.plays))) err(`${p}.plays`, `on a contact point only, what a hand of whoever plays the thing does there: ${PLAYS.join(', ')}`);
    // #8300: a point on a moving part moves with it; the part is one `geometry.parts` declares.
    if (pt.part !== undefined && !(typeof pt.part === 'string' && isObj(entry.geometry?.parts?.[pt.part]))) err(`${p}.part`, 'a moving part geometry.parts declares');
    if (!POINT_ROLES.includes(pt.role)) err(`${p}.role`, `must be one of ${POINT_ROLES.join(', ')}`);
    for (const k of ['connector', 'mates']) if ((pt.role === 'joint') !== (typeof pt[k] === 'string' && IDENT.test(pt[k]))) err(`${p}.${k}`, 'a joint point, and only one, names its connector kind and the kind it mates with, lower_snake_case');
    vec(pt.at_mm, `${p}.at_mm`, err);
    if (pt.yaw_mdeg !== undefined && !isInt(pt.yaw_mdeg)) err(`${p}.yaw_mdeg`, 'whole millidegrees');
    if (pt.hand_offsets_mm !== undefined && (!['grip', 'hand_over'].includes(pt.role) || !handOffsets(pt.hand_offsets_mm))) err(`${p}.hand_offsets_mm`, 'grip or hand_over only: two centered three-integer vectors in millimetres convertible to signed 64-bit micrometres');
    // E101.1: the brace a join point counts toward, the kind's own name for it (a rack frame's two posts)
    if (pt.brace !== undefined && pt.role !== 'joint') err(`${p}.brace`, 'a brace is named on a joint point only: the brace a join there counts toward');
    else if (pt.brace !== undefined && !(typeof pt.brace === 'string' && IDENT.test(pt.brace))) err(`${p}.brace`, 'the brace\'s name, lower_snake_case');
  }
  // E101.1: at how many different heights each brace must be joined; absent means 1
  if (state.brace_levels !== undefined && !(isObj(state.brace_levels) && state.brace_levels.type === 'int' && isInt(state.brace_levels.default) && state.brace_levels.default >= 1)) err('state.brace_levels', 'an int field: at how many different heights each brace must be joined, a whole number from 1');
  // #9133: a kind held standing (it states a hold crew and declares no joining link: other parts join to it, a frame, a
  // bent) that is raised and laid down about its foot (`part:raise`, `part:lower`) says both where its foot is and how
  // many raise it. One that says neither is put standing and carried standing, and is not checked here.
  if (state.hold_crew !== undefined && entry.links === undefined && (points.foot !== undefined || state.raise_crew !== undefined)) {
    if (points.foot?.role !== 'contact') err('points.foot', 'a kind held standing that says how many raise it names its foot, a contact point at its origin, the point it is raised and laid down about');
    if (!(isObj(state.raise_crew) && state.raise_crew.type === 'int' && isInt(state.raise_crew.default) && state.raise_crew.default >= 2)) err('state.raise_crew', 'a kind held standing that names its foot says how many raise and lower it: an int field whose default is 2 or more');
  }
  for (const [name, s] of Object.entries(slots)) {
    const p = `slots.${name}`;
    if (name in points) err(p, `"${name}" is already a point; a part's name is used once`);
    if (!isObj(s)) { err(p, 'a slot is an object'); continue; }
    only(s, ['admits', 'posture', 'most', 'at_mm', 'yaw_mdeg', 'turn_mdeg', 'approach_mdeg', 'stand', 'board_mm', 'fits_mm', 'apart_mm', 'arrange', 'kinds', 'row', 'place', 'end', 'joins', 'holds_mm', 'grips_mm', 'places_mm', 'hang', 'hands_at', 'by_name', 'edge_mm', 'length_mm', 'slope_mdeg'], p, err);
    if (s.joins !== undefined) placeJoins(name, s.joins, slots, p, err);
    // #8301: the point a body in a sitting place works at with its hands (a diner's bowl), a contact of this kind
    if (s.hands_at !== undefined && !(s.admits === 'body' && s.posture === 'sit' && typeof s.hands_at === 'string' && points[s.hands_at]?.role === 'contact')) err(`${p}.hands_at`, "a sitting place's only: names a point whose role is contact, the one a body in it works at with its hands");
    // #10926: a place the world chooses for nobody: no argument that picks a free place may name it, and one act takes it
    if (s.by_name !== undefined) {
      if (!(s.by_name === true && s.admits === 'body')) err(`${p}.by_name`, "true, on a body's slot only: the world gives it to nobody who did not ask for it");
      for (const [fn, f] of Object.entries(isObj(entry.forms) ? entry.forms : {})) for (const [key, t] of Object.entries(isObj(f?.takes) ? f.takes : {})) {
        if (t?.type === 'slot' && t.select?.of === 'free_slots' && !(Array.isArray(t.of) && !t.of.includes(name))) err(`forms.${fn}.takes.${key}.of`, `lists the places it picks from, without "${name}", which the world gives to nobody unasked`);
      }
    }
    // the way what is in it faces (+z turned by it), as a thing placed live is given its slots (defined::slots_of)
    if (s.yaw_mdeg !== undefined && !isInt(s.yaw_mdeg)) err(`${p}.yaw_mdeg`, 'whole millidegrees');
    if (s.approach_mdeg !== undefined && ![0, 180000].includes(s.approach_mdeg)) err(`${p}.approach_mdeg`, '0 or 180000 millidegrees');
    if (s.turn_mdeg !== undefined && !isInt(s.turn_mdeg)) err(`${p}.turn_mdeg`, 'whole millidegrees');
    if (!SLOT_ADMITS.includes(s.admits)) err(`${p}.admits`, `must be one of ${SLOT_ADMITS.join(', ')}`);
    if (s.posture !== undefined && (s.admits !== 'body' || !POSTURES.includes(s.posture))) err(`${p}.posture`, `a body's slot only, one of ${POSTURES.join(', ')}`);
    if (!(isInt(s.most) && s.most > 0)) err(`${p}.most`, 'how many it admits, a whole number above zero');
    vec(s.at_mm, `${p}.at_mm`, err);
    if (s.fits_mm !== undefined) vec(s.fits_mm, `${p}.fits_mm`, err, true);
    if (s.stand !== undefined && points[s.stand]?.role !== 'stand') err(`${p}.stand`, 'names a point whose role is stand');
    if (s.board_mm !== undefined && !(s.admits === 'body' && s.stand !== undefined && isInt(s.board_mm) && s.board_mm > 0)) err(`${p}.board_mm`, "a body's slot with a stand point only: how far from the slot, in whole millimetres above zero, the clear ground it is got onto from may be when no body can stand at its stand point (a boat afloat)");
    // #11741: a place to lie in, not only on: over how high an edge one gets in, how far it goes on from its point to the feet and to the head, and how
    // steeply it rises under the back. Drawn by the page; the world reads none of them
    const lies = s.admits === 'body' && s.posture === 'lie';
    if (s.edge_mm !== undefined && !(lies && s.stand !== undefined && isInt(s.edge_mm) && Array.isArray(s.at_mm) && s.edge_mm > s.at_mm[1] && s.edge_mm <= 1100)) err(`${p}.edge_mm`, "a lying place with a stand point only: how high the edge is one gets in over, in whole millimetres in the thing's frame, above the place's own point and at most 1100");
    if (s.length_mm !== undefined && !(lies && Array.isArray(s.length_mm) && s.length_mm.length === 2 && s.length_mm.every(n => isInt(n) && n >= 300 && n <= 3000))) err(`${p}.length_mm`, 'a lying place only: how far it goes on from its point, [to the end at the feet, to the end at the head], each 300 to 3000 whole millimetres');
    if (s.slope_mdeg !== undefined && !(lies && s.length_mm !== undefined && isInt(s.slope_mdeg) && s.slope_mdeg >= 0 && s.slope_mdeg <= 60000)) err(`${p}.slope_mdeg`, 'a lying place that says its length only: how steeply it rises from its point to the end at the head, 0 to 60000 millidegrees');
    // #5883: how far apart a body slot's places are, when it holds several (E16's grid, a body's clearance at least)
    if (s.apart_mm !== undefined && !(s.admits === 'body' && isInt(s.most) && s.most > 1 && isInt(s.apart_mm) && s.apart_mm > 0)) err(`${p}.apart_mm`, "a body's slot of several places only: how far apart its places are, in whole millimetres above zero");
    if (s.arrange !== undefined) arrange(s, points, `${p}.arrange`, err);
    // #7373: a body's place reached by a line of holds, foot to top, each rising at most 600 mm from the floor, from the
    // hold before, and to the place (replica::kinds::defined, `kind.holds-not-a-line`)
    if (s.holds_mm !== undefined) {
      const ok = s.admits === 'body' && Array.isArray(s.holds_mm) && s.holds_mm.length > 0
        && s.holds_mm.every(h => Array.isArray(h) && h.length === 3 && h.every(isInt));
      const ys = ok ? [0, ...s.holds_mm.map(h => h[1]), Array.isArray(s.at_mm) ? s.at_mm[1] : NaN] : [];
      const rises = ys.every((y, i) => i === 0 || (y - ys[i - 1] <= 600 && (i === ys.length - 1 ? y >= ys[i - 1] : y > ys[i - 1])));
      if (!ok || !rises) err(`${p}.holds_mm`, "a body's slot only: its line of holds, foot to top, each [x, y, z] in whole millimetres, rising from the floor to the slot's point at most 600 mm a step");
    }
    // #7525: a line's grips, points only the hands hold, each at least 150 mm from the line the feet take (the stand
    // point, each hold, the place) (replica::kinds::defined, `kind.grip-in-path`)
    if (s.grips_mm !== undefined) {
      const isPt = (h) => Array.isArray(h) && h.length === 3 && h.every(isInt);
      const ok = Array.isArray(s.holds_mm) && Array.isArray(s.grips_mm) && s.grips_mm.every(isPt);
      const feet = [points[s.stand]?.at_mm, ...(Array.isArray(s.holds_mm) ? s.holds_mm : []), s.at_mm].filter(isPt);
      // on the thing (inside geometry.bounds_mm, as Rust's `kind.grip-in-path` asks) and clear of the feet's line
      const b = entry.geometry?.bounds_mm;
      const inside = (q) => Array.isArray(b) && b.length === 3 && 2 * Math.abs(q[0]) <= b[0] && q[1] >= 0 && q[1] <= b[1] && 2 * Math.abs(q[2]) <= b[2];
      const clear = (q) => inside(q) && feet.every((a, i) => i === 0 || segmentDistance(q, feet[i - 1], a) >= GRIP_CLEAR_MM);
      if (!ok || !s.grips_mm.every(clear)) err(`${p}.grips_mm`, `a line of holds' grips only: points the hands hold, each [x, y, z] in whole millimetres, inside geometry.bounds_mm and at least ${GRIP_CLEAR_MM} mm from the line the feet take (the stand point, each hold, the slot's point)`);
      // and reached: some point the feet take is 600 to 1400 mm below it and within 500 mm across (`kind.grip-out-of-reach`)
      const reached = (q) => feet.some(f => q[1] - f[1] >= GRIP_BAND_MM[0] && q[1] - f[1] <= GRIP_BAND_MM[1] && Math.hypot(q[0] - f[0], q[2] - f[2]) <= GRIP_REACH_MM);
      if (ok && s.grips_mm.every(clear) && !s.grips_mm.every(reached)) err(`${p}.grips_mm`, `out of reach: each grip ${GRIP_BAND_MM[0]} to ${GRIP_BAND_MM[1]} mm above a point the feet take (the stand point, each hold, the slot's point) and within ${GRIP_REACH_MM} mm across of it`);
    }
    // #7748: a thing slot of several names a place for each, so what it holds is drawn apart, never in one point
    // (replica::kinds::defined::slot_places). A slot of one needs none; one of several with a point and none is refused.
    if (s.admits === 'thing' && isInt(s.most) && s.most > 1 && Array.isArray(s.at_mm) && s.places_mm === undefined) err(`${p}.places_mm`, `kind.slot-one-point: it admits ${s.most} things at one point; name a place for each, [x, y, z] in whole millimetres, ${s.most} of them`);
    if (s.places_mm !== undefined) {
      const isPt = (h) => Array.isArray(h) && h.length === 3 && h.every(isInt);
      const ok = s.admits === 'thing' && isInt(s.most) && s.most > 1 && Array.isArray(s.places_mm) && s.places_mm.length === s.most && s.places_mm.every(isPt);
      const apart = ok && new Set(s.places_mm.map(q => q.join())).size === s.most;
      if (!ok || !apart) err(`${p}.places_mm`, `kind.slot-places: a thing slot of several only: one place for each thing it admits (${s.most}), each [x, y, z] in whole millimetres, no two the same`);
    }
    // #7748: a thing held in it hangs from its place (a cloth on a line): its long side down, its top edge at the place
    if (s.hang !== undefined && !(s.hang === true && s.admits === 'thing' && Array.isArray(s.fits_mm))) err(`${p}.hang`, 'kind.slot-hang: a thing slot with fits_mm only: true when what it holds hangs from its place, its top edge there, the longer of the width and depth it fits hanging down');
    if (s.kinds !== undefined && !(s.admits === 'thing' && Array.isArray(s.kinds) && s.kinds.length > 0 && s.kinds.every(k => typeof k === 'string' && KIND.test(k)))) err(`${p}.kinds`, 'a thing slot only: the kinds it admits, a list of "namespace:name" (none listed admits any thing)');
  }
  // Not too many places and boxes (replica::kinds::defined::not_too_many).
  const placed = Object.entries(slots).filter(([, s]) => s?.admits === 'thing').map(([n, s]) => [n, Array.isArray(s.places_mm) ? s.places_mm.length : 1]);
  for (const [n, k] of placed) if (k > SLOT_PLACES_MOST) err(`slots.${n}.places_mm`, `kind.too-many: ${k} places; a slot has at most ${SLOT_PLACES_MOST}`);
  const inAll = placed.reduce((sum, [, k]) => sum + k, 0);
  if (inAll > PLACES_MOST) err('slots', `kind.too-many: its slots for things have ${inAll} places in all; a kind has at most ${PLACES_MOST}`);
  const whiles = Array.isArray(entry.geometry?.while) ? entry.geometry.while : [];
  const boxes = [entry.geometry, ...whiles].reduce((sum, g) => sum + (Array.isArray(g?.solids_mm) ? g.solids_mm.length : 0), 0);
  if (boxes > SOLIDS_MOST) err('geometry.solids_mm', `kind.too-many: ${boxes} boxes; a kind has at most ${SOLIDS_MOST}`);
  rows(slots, err);
  places(entry, points, slots, err);
  played(entry, points, slots, err);
  if (entry.geometry !== undefined) {
    if (!isObj(entry.geometry)) err('geometry', 'an object');
    else {
      only(entry.geometry, ['bounds_mm', 'front', 'solids_mm', 'tops', 'floors', 'stairs', 'ladders', 'deck', 'border', 'doorway', 'while', 'under', 'clear_mm', 'parts'], 'geometry', err); movingParts(entry, err); vec(entry.geometry.bounds_mm, 'geometry.bounds_mm', err, true);
      // The thing's own walk boxes, [cx, cz, hx, hz, yaw_mdeg, y0, y1] in whole mm, as the engine reads them (solids_of).
      const sol = entry.geometry.solids_mm;
      const boxed = v => Array.isArray(v) && v.length > 0 && v.every(r => Array.isArray(r) && r.length === 7 && r.every(isInt) && r[2] >= 0 && r[3] >= 0 && r[5] >= 0 && r[6] > r[5]);
      if (sol !== undefined && !boxed(sol) && !(whiles.length > 0 && Array.isArray(sol) && sol.length === 0)) err('geometry.solids_mm', 'a list of walk boxes, each seven whole millimetres [cx, cz, hx, hz, yaw_mdeg, y0, y1]: half sizes and heights none below 0, the top above the bottom');
      // #10175: the tops things are set down on, as drawn (replica::kinds::ways::Top)
      const tops = entry.geometry.tops, pair = v => Array.isArray(v) && v.length === 2 && v.every(isInt);
      if (tops !== undefined && !(Array.isArray(tops) && tops.length > 0 && tops.length <= 16)) err('geometry.tops', 'a list of 1 to 16 tops, or left out');
      else (tops ?? []).forEach((t, k) => {
        const p = `geometry.tops.${k}`;
        if (!isObj(t)) { err(p, 'an object'); return; }
        only(t, ['top_mm', 'size_mm', 'at_mm'], p, err);
        if (!(isInt(t.top_mm) && t.top_mm > 0)) err(`${p}.top_mm`, 'a whole number of mm above 0');
        if (!(pair(t.size_mm) && t.size_mm.every(v => v > 0))) err(`${p}.size_mm`, '[x, z] in whole mm, above 0 each way');
        if (t.at_mm !== undefined && !pair(t.at_mm)) err(`${p}.at_mm`, '[x, z] in whole mm');
        // Within the thing's bounds, but for 50 mm (kinds::defined::tops_within).
        const b = entry.geometry.bounds_mm, past = (i, k) => 2 * Math.abs(t.at_mm?.[i] ?? 0) + t.size_mm[i] > b[k] + 100;
        if (pair(t.size_mm) && Array.isArray(b) && (t.top_mm > b[1] + 50 || past(0, 0) || past(1, 2))) err(p, 'a top lies within geometry.bounds_mm');
      });
      // #11070: how a thing laid along a line is walked above the ground (replica::kinds::ways::Deck)
      const deck = entry.geometry.deck, within = {width_mm: [600, 20000], rise_mm: [0, 10000], over_water_mm: [200, 10000], platform_mm: [1000, 20000]};
      if (deck !== undefined && !isObj(deck)) err('geometry.deck', 'an object');
      else if (deck) {
        only(deck, Object.keys(within), 'geometry.deck', err);
        for (const [k, [least, most]] of Object.entries(within)) if ((deck[k] !== undefined || k === 'width_mm') && !(isInt(deck[k]) && deck[k] >= least && deck[k] <= most)) err(`geometry.deck.${k}`, `a whole number of mm, ${least} to ${most}`);
        if (deck.rise_mm !== undefined && deck.over_water_mm !== undefined) err('geometry.deck', 'rise_mm (a hump from bank to bank) or over_water_mm (level, one bank), not both');
        if (deck.platform_mm !== undefined && deck.over_water_mm === undefined) err('geometry.deck.platform_mm', 'only with over_water_mm: the end that has no bank');
      }
      // #11141: how a thing laid along a line stands up and stops who comes to it, as `Border` in ways.rs reads it.
      const border = entry.geometry.border, sizes = {thick_mm: [50, 5000], high_mm: [50, 12000]};
      if (border !== undefined && !isObj(border)) err('geometry.border', 'an object');
      else if (border) {
        only(border, Object.keys(sizes), 'geometry.border', err);
        for (const [k, [least, most]] of Object.entries(sizes)) if (!(isInt(border[k]) && border[k] >= least && border[k] <= most)) err(`geometry.border.${k}`, `a whole number of mm, ${least} to ${most}`);
        if (deck !== undefined) err('geometry.border', 'deck (walked along its line) or border (stands in the way along it), not both');
      }
      // And one that is a doorway by itself, a gate, as `Gateway` in ways.rs reads it.
      const {doorway, bounds_mm: size} = entry.geometry, opens = entry.state?.[doorway];
      if (doorway !== undefined) {
        if (typeof doorway !== 'string' || opens?.type !== 'bool' || opens.default !== false) err('geometry.doorway', 'the name of a state of the thing, a yes or no that begins as no: whether it stands open');
        if (!(size?.[0] >= 800 && size[0] <= 20000)) err('geometry.doorway', 'on a thing 800 to 20000 mm wide');
        if (deck !== undefined || border !== undefined) err('geometry.doorway', 'doorway, or deck or border, not both');
      }
      // #11564: what stands only while a state has a value, as `follows.rs` reads it.
      if (entry.geometry.while !== undefined) {
        if (!(whiles.length > 0 && whiles.length <= 16)) err('geometry.while', 'a list of 1 to 16 rows, or left out');
        if (!Array.isArray(sol)) err('geometry.solids_mm', 'beside while it says what always stands, [] when nothing does');
        for (const word of ['deck', 'border', 'doorway']) if (entry.geometry[word] !== undefined) err('geometry.while', `not together with geometry.${word}`);
        for (const word of ['building', 'roams', 'vehicle', 'ride']) if (entry[word] !== undefined) err('geometry.while', `not together with a ${word} section`);
        whiles.forEach((w, k) => {
          const p = `geometry.while.${k}`;
          if (!isObj(w)) { err(p, 'an object'); return; }
          only(w, ['field', 'is', 'solids_mm', 'floors'], p, err);
          const of = entry.state?.[w.field];
          if (typeof w.field !== 'string' || !['bool', 'enum', 'int'].includes(of?.type)) { err(`${p}.field`, 'a bool, an enum or an int of the thing\'s state'); return; }
          const known = v => typeof v === 'string' && (of.type === 'bool' ? ['true', 'false'].includes(v) : of.type === 'enum' ? (of.values ?? []).some(n => String(n).split(':').at(-1) === v) : /^(0|-?[1-9]\d*)$/.test(v));
          if (!(Array.isArray(w.is) && w.is.length > 0 && w.is.every(known))) err(`${p}.is`, `a list of values of ${w.field}, each in quotes`);
          if (w.solids_mm !== undefined && !boxed(w.solids_mm)) err(`${p}.solids_mm`, 'a list of walk boxes, as geometry.solids_mm');
          const flat = f => isObj(f) && isInt(f.top_mm) && pair(f.size_mm) && f.size_mm.every(v => v > 0) && (f.at_mm === undefined || pair(f.at_mm)) && f.while_joined === undefined;
          if (w.floors !== undefined && !(Array.isArray(w.floors) && w.floors.length > 0 && w.floors.every(flat))) err(`${p}.floors`, 'a list of floors, as geometry.floors, none while_joined');
          if (w.solids_mm === undefined && w.floors === undefined) err(p, 'solids_mm or floors, or both');
        });
      }
      if (entry.geometry.front !== undefined && !FRONTS.includes(entry.geometry.front)) err('geometry.front', `one of ${FRONTS.join(', ')}: "z" is the front the frame names, "none" a thing with no front (a round table)`);
      // The ground under its slots (E107): "boxed", the default, blocks the span of its legs up to a seat or a top; "open" never does (a rack's parts).
      if (entry.geometry.under !== undefined && !['boxed', 'open'].includes(entry.geometry.under)) err('geometry.under', '"boxed" (the default) or "open": whether the ground under its slots is blocked');
      // How far round its middle nobody sits, kneels or lies down on the ground, as worldd's acts/free_ground.rs reads it (#11864).
      const clear = entry.geometry.clear_mm;
      if (clear !== undefined && !(isInt(clear) && clear >= 1 && clear <= 2500)) err('geometry.clear_mm', 'a whole number of mm, 1 to 2500: how far round its middle nobody sits or lies down on the ground');
    }
  }

  const ctx = {state, links, points, slots, forms, text, roles: isObj(entry.roles) ? entry.roles : {}, areas: isObj(entry.areas) ? entry.areas : {}};
  for (const [name, f] of Object.entries(forms)) {
    if (!IDENT.test(name)) err(`forms.${name}`, 'a form name is lower_snake_case');
    form(f, `forms.${name}`, ctx, err);
  }
  reactions(entry, ctx, err);
  for (const [key, v] of Object.entries(text)) if (typeof v !== 'string' || !IDENT.test(key)) err(`text.${key}`, 'text is a table of name to words');
  if (entry.looks !== undefined && !isObj(entry.looks)) err('looks', 'an object (its table is SA-D1a\'s)');
  faces(entry, state, links, forms, err);
  laid(entry, state, err);
  givesOff(entry, state, err);
  if (entry.card !== undefined) card(entry.card, text, points, slots, err);
  crew(entry, err);
  // #10933: its own movements, and every movement it names, as the world checks them (own-moves.mjs).
  if (entry.moves !== undefined) { const why = ownMovesWrong(entry), at = why?.indexOf(': '); if (why) err(why.slice(0, at), why.slice(at + 2)); }
  for (const [name, h] of Object.entries(section(entry, 'howtos', err))) {
    const p = `howtos.${name}`;
    if (!isObj(h)) { err(p, 'a how-to is an object'); continue; }
    only(h, ['text', 'steps'], p, err);
    if (!(h.text in text)) err(`${p}.text`, 'names an entry of the text table');
    if (!Array.isArray(h.steps) || h.steps.length === 0) err(`${p}.steps`, 'a list of forms');
    else h.steps.forEach((s, i) => {
      if (!isObj(s) || !(s.form in forms)) { err(`${p}.steps.${i}.form`, 'names a form of this kind'); return; }
      only(s, ['form', 'args'], `${p}.steps.${i}`, err);
      // #7615: the values a step's act is sent with, as an agent reads them: a count or duration its form takes, or one
      // of a choice's values (a legal first move, the side a step takes).
      if (s.args === undefined) return;
      if (!isObj(s.args)) { err(`${p}.steps.${i}.args`, 'an object of argument name to value'); return; }
      const takes = isObj(forms[s.form].takes) ? forms[s.form].takes : {};
      for (const [k, v] of Object.entries(s.args)) {
        const t = takes[k], ap = `${p}.steps.${i}.args.${k}`;
        if (!isObj(t)) err(ap, `not an argument ${s.form} takes`);
        else if (t.type === 'count' || t.type === 'duration') { if (!(isInt(v) && v >= 0)) err(ap, 'a whole number, zero or more'); }
        else if (Array.isArray(t.of)) { if (!t.of.includes(v)) err(ap, `one of ${t.of.join(', ')}`); }
        else err(ap, 'a how-to gives counts, durations and choices; a thing, a slot or words are the agent\'s');
      }
    });
  }
  return errors;
}

// #6479: how a body slot's several places stand (replica::arrange): a shape, its spacing, and which way each faces.
const ARRANGE_SHAPES = Object.freeze(['grid', 'rows', 'line', 'pairs']);
const ARRANGE_FACINGS = Object.freeze(['front', 'centre', 'partner']);
function arrange(s, points, p, err) {
  const a = s.arrange;
  if (!isObj(a)) { err(p, 'an object: {shape, apart_mm, row_mm, facing}'); return; }
  only(a, ['shape', 'apart_mm', 'row_mm', 'facing'], p, err);
  if (!(s.admits === 'body' && isInt(s.most) && s.most > 1)) err(p, "a body's slot of several places only");
  if (a.shape !== undefined && !ARRANGE_SHAPES.includes(a.shape)) err(`${p}.shape`, `one of ${ARRANGE_SHAPES.join(', ')}`);
  for (const k of ['apart_mm', 'row_mm']) if (a[k] !== undefined && !(isInt(a[k]) && a[k] > 0)) err(`${p}.${k}`, 'whole millimetres above zero');
  const f = a.facing;
  if (f === undefined) return;
  if (f === 'partner' && a.shape !== 'pairs') err(`${p}.facing`, 'partner is for pairs: the two of a pair face each other');
  else if (!(ARRANGE_FACINGS.includes(f) || (typeof f === 'string' && Object.hasOwn(points, f)))) err(`${p}.facing`, `one of ${ARRANGE_FACINGS.join(', ')}, or a point of this entry each place faces`);
}

// Rules that hold anywhere in an entry: no floats, nothing in ticks, words by reference, no Soul named in a value.
function scan(v, path, err, key = '', step = false, part = 'whole') {
  if (typeof v === 'number' && !isInt(v)) err(path, `a floating-point number (${v}); write a whole number in stated units`);
  else if (typeof v === 'number') {
    const [most, what] = mostOf(key, step, part), least = leastOf(key, step, part);
    if (v < least || v > most) err(path, `${v} is not ${what}, from ${least} to ${most}; next: write a number in that range`);
  } else if (typeof v === 'string' && !path.startsWith('text.')) {
    if (TICK.test(v)) err(path, 'nothing is counted in ticks; durations are microseconds, rates per second');
    if (SOUL_ID.test(v)) err(path, 'names a Soul inside a field; a relation is a link');
    if (/\s/.test(v)) err(path, 'human words go in the text table and are named by reference');
  } else if (Array.isArray(v)) v.forEach((x, i) => scan(x, `${path}.${i}`, err, key, step, part));
  else if (isObj(v)) for (const [k, x] of Object.entries(v)) {
    const p = path ? `${path}.${k}` : k;
    if (TICK.test(k)) err(p, 'nothing is counted in ticks; durations are microseconds, rates per second');
    scan(x, p, err, k, 'step' in v, partOf(part, k));
  }
}

/** Where a load's crew stands (#9006, section 26, beside the meaning; replica::kinds::crew): its two carriers'
 *  places (`carry_mm`, back then front) and its two holders' (`hold_mm`, left then right), each [x, y, z] whole mm in
 *  its own frame, and how far outside a place's line its crew stops to put it in (`put_off_mm`). */
export const CREW_KEYS = ['carry_mm', 'put_off_mm', 'hold_mm'];
/** The most any crew number may be from zero, mm: a kind's bounds' limit (replica::kinds::defined::BOUNDS_MOST_MM). The
 *  Rust check takes the same range and gives the same words (#9070). */
export const CREW_MOST_MM = 1_000_000;
function crew(entry, err) {
  const c = entry.crew;
  if (c === undefined) return;
  if (!isObj(c)) { err('crew', 'an object of carry_mm, put_off_mm and hold_mm'); return; }
  only(c, CREW_KEYS, 'crew', err);
  if (!CREW_KEYS.some((k) => c[k] !== undefined)) err('crew', 'says at least one of carry_mm, put_off_mm and hold_mm');
  const mm = (n) => isInt(n) && Math.abs(n) <= CREW_MOST_MM;
  const isPt = (q) => Array.isArray(q) && q.length === 3 && q.every(mm);
  for (const k of ['carry_mm', 'hold_mm']) {
    const v = c[k];
    if (v !== undefined && !(Array.isArray(v) && v.length === 2 && v.every(isPt) && v[0].join() !== v[1].join())) err(`crew.${k}`, `two different places, each [x, y, z] in whole millimetres from -${CREW_MOST_MM} to ${CREW_MOST_MM}`);
  }
  if (c.put_off_mm !== undefined && !(mm(c.put_off_mm) && c.put_off_mm > 0)) err('crew.put_off_mm', `whole millimetres from 1 to ${CREW_MOST_MM}`);
}

function section(entry, key, err) {
  const v = entry[key];
  if (v === undefined) return {};
  if (!isObj(v)) { err(key, 'a table of name to value'); return {}; }
  for (const name of Object.keys(v)) if (!IDENT.test(name)) err(`${key}.${name}`, 'a name is lower_snake_case');
  return v;
}

// A card is the line a search ranks a kind on: its purpose (its length is the check's rule), one category word,
// synonyms, its common name (#8036: what a thing of the kind is called in plain words when it has no title), and its
// named parts (#6449). All are words, so all are named by reference to the text table.
function card(c, text, points, slots, err) {
  if (!isObj(c)) { err('card', 'an object'); return; }
  only(c, ['text', 'category', 'synonyms', 'name', 'parts'], 'card', err);
  if (!(typeof c.text === 'string' && c.text in text)) err('card.text', 'names an entry of the text table');
  if (c.category !== undefined) {
    if (!(typeof c.category === 'string' && c.category in text)) err('card.category', 'names an entry of the text table (one word)');
    else if (/\s/.test(text[c.category].trim())) err('card.category', 'one word: its text entry has more than one');
  }
  if (c.synonyms !== undefined) {
    if (!Array.isArray(c.synonyms) || c.synonyms.length === 0) err('card.synonyms', 'a list of names of the text table');
    else c.synonyms.forEach((k, i) => { if (!(typeof k === 'string' && k in text)) err(`card.synonyms.${i}`, 'names an entry of the text table (the words themselves are not written here)'); });
  }
  if (c.name !== undefined) {
    if (!(typeof c.name === 'string' && c.name in text)) err('card.name', 'names an entry of the text table (the words themselves are not written here)');
    else { const n = text[c.name].trim().split(/\s+/).length; if (n > 3) err('card.name', `one to three words: its text entry has ${n}`); }
  }
  // A named part ("the pool table's break end") is words for one point or slot of the kind, never a node.
  if (c.parts !== undefined) {
    if (!Array.isArray(c.parts) || c.parts.length === 0 || c.parts.length > CARD_PARTS_MOST) { err('card.parts', `a list of one to ${CARD_PARTS_MOST} named parts`); return; }
    c.parts.forEach((part, i) => {
      const p = `card.parts.${i}`;
      if (!isObj(part)) { err(p, 'a part is an object, {"name", "aka", "at"}'); return; }
      only(part, ['name', 'aka', 'at'], p, err);
      const words = (k, at) => {
        if (!(typeof k === 'string' && k in text)) err(at, 'names an entry of the text table (the words themselves are not written here)');
        else { const n = text[k].trim().split(/\s+/).length; if (n > 3) err(at, `one to three words: its text entry has ${n}`); }
      };
      words(part.name, `${p}.name`);
      if (part.aka !== undefined) {
        if (!Array.isArray(part.aka) || part.aka.length === 0) err(`${p}.aka`, 'a list of names of the text table');
        else part.aka.forEach((k, j) => words(k, `${p}.aka.${j}`));
      }
      if (!(typeof part.at === 'string' && (Object.hasOwn(points, part.at) || Object.hasOwn(slots, part.at)))) err(`${p}.at`, 'names a point or a slot of this entry');
    });
  }
}

/**
 * #8300: a thing's moving parts (`geometry.parts`): each turns about the vertical (`axis` "y") through `pivot_mm` by
 * the millidegrees its `field`'s value names (`turn_mdeg`, by the value's words), `edge_mm` its far edge at rest. The
 * world reads them (`v2/crates/replica/src/kinds/parts.rs`); the looks table draws the same turn: a `rotate` row on
 * the part's name about y with the same field and turns, and its shapes turning about the same pivot.
 */
function movingParts(entry, err) {
  const parts = entry.geometry.parts;
  if (parts === undefined) return;
  if (!isObj(parts)) { err('geometry.parts', 'an object: each moving part by its name'); return; }
  for (const [name, part] of Object.entries(parts)) {
    const p = `geometry.parts.${name}`;
    if (!isObj(part)) { err(p, 'an object'); continue; }
    only(part, ['field', 'axis', 'pivot_mm', 'edge_mm', 'turn_mdeg'], p, err);
    if (part.axis !== 'y') err(`${p}.axis`, '"y": a part turns about the vertical');
    if (!isObj(entry.state?.[part.field])) err(`${p}.field`, 'a state field: the one whose value turns it');
    vec(part.pivot_mm, `${p}.pivot_mm`, err); vec(part.edge_mm, `${p}.edge_mm`, err);
    const turns = part.turn_mdeg;
    if (!isObj(turns) || !Object.values(turns).every(isInt)) { err(`${p}.turn_mdeg`, 'each value\'s words and its turn, whole millidegrees'); continue; }
    const table = Array.isArray(entry.looks?.table) ? entry.looks.table : [];
    const row = table.find(t => t?.part === name && t?.do === 'rotate');
    const same = row && row.axis === 'y' && row.field === part.field && isObj(row.at)
      && Object.keys(turns).length === Object.keys(row.at).length && Object.entries(turns).every(([k, v]) => row.at[k] === v);
    if (!same) err(`${p}.turn_mdeg`, 'the looks table turns the part the same way: a rotate row on it about y, of the same field, with the same turns');
    const shapes = Array.isArray(entry.looks?.shape?.shapes) ? entry.looks.shape.shapes.filter(s => s?.role === name) : [];
    if (shapes.some(s => !Array.isArray(s.pivot) || s.pivot.some((v, i) => v !== part.pivot_mm?.[i]))) err(`${p}.pivot_mm`, 'the looks turn each of the part\'s shapes about the same pivot');
  }
}

function only(obj, keys, path, err) {
  for (const k of Object.keys(obj)) if (!keys.includes(k)) err(`${path}.${k}`, path.startsWith('forms.') && WHEN_KEY.test(k) ? `${WHEN_REASON} (unknown key "${k}")` : `unknown key; expected ${keys.join(', ')}`);
}

function numbered(table, key, err) {
  const seen = new Map();
  for (const [name, f] of Object.entries(table)) {
    if (!isObj(f)) continue;
    if (!(isInt(f.n) && f.n > 0)) { err(`${key}.${name}.n`, 'every field has a stable number, a whole number above zero'); continue; }
    if (seen.has(f.n)) err(`${key}.${name}.n`, `number ${f.n} is already ${seen.get(f.n)}'s`);
    seen.set(f.n, name);
  }
}

/** Check one audience rule. `links` is this kind's link table, so a `linked` rule can only name a link the kind has. */
function rule(a, path, links, err) {
  if (!isObj(a)) { err(path, `a rule is an object, {"rule": one of ${AUDIENCE_RULES.join(', ')}}`); return; }
  if (!AUDIENCE_RULES.includes(a.rule)) { err(`${path}.rule`, `must be one of ${AUDIENCE_RULES.join(', ')}`); return; }
  only(a, a.rule === 'linked' ? ['rule', 'link'] : ['rule'], path, err);
  if (a.rule === 'linked' && !(typeof a.link === 'string' && a.link in links)) err(`${path}.link`, 'names a link type of this kind (a rule never names a Soul)');
}

function audience(obj, path, links, err) {
  if (obj.audience === undefined) err(`${path}.audience`, 'every field says who may see it; the default is written out, never implied');
  else rule(obj.audience, `${path}.audience`, links, err);
}

/** The rule that decides who may see a state field: its own, or, when the kind is closed and names it, the container's. */
export function audienceOf(entry, name) {
  if (entry.closed?.fields?.includes(name)) return entry.closed.audience;
  return entry.state?.[name]?.audience;
}

/** A closed kind: the fields it names (stock counts) and its children take the container's own audience until it is opened (Engine v2 E22, #2792). */
function closed(c, state, links, err) {
  if (!isObj(c)) { err('closed', 'an object: {"audience": rule, "fields": [state field names]}'); return; }
  only(c, ['audience', 'fields'], 'closed', err);
  if (c.audience === undefined) err('closed.audience', 'the container\'s own audience, written out');
  else rule(c.audience, 'closed.audience', links, err);
  if (!Array.isArray(c.fields)) { err('closed.fields', 'a list of state field names'); return; }
  c.fields.forEach((n, i) => { if (!(n in state)) err(`closed.fields.${i}`, `"${n}" is not a state field of this kind`); });
}

/** The kinds this thing holds as child nodes (a sign-up sheet's slots, a board's squares): a record that points at a
 *  Soul or a thing is a child with a link, not a list item (Engine v2 F11, #2774). */
function children(table, err) {
  for (const [name, c] of Object.entries(table)) {
    const p = `children.${name}`;
    if (!isObj(c)) { err(p, 'a child is an object: {"kind": "namespace:name", "most": a whole number}'); continue; }
    only(c, ['kind', 'most'], p, err);
    if (!(typeof c.kind === 'string' && KIND.test(c.kind))) err(`${p}.kind`, 'a kind, "namespace:name"');
    if (!(isInt(c.most) && c.most > 0)) err(`${p}.most`, 'how many children at most, a whole number above zero');
  }
}

/** Stock: the things a container is known to hold, yielded when taken (SA-F12, #2851). A stock is a count in an int
 *  state field that is capped at both ends, so it runs out; taking makes one thing in the actor's hand and lowers the
 *  count in the same batch (#6369: the engine binds the take as the make and the count by -1). It fills again only by a
 *  form: its take arms a world form by "timer", and that form sets the count (#6369). Free to take for now: buying, lending
 *  and debts are not here. What a stocked thing carries by reference (a book's title and first page) comes from a
 *  library the world's creator supplies; the entry only names the text fields. */
export const STOCK_KEYS = ['kind', 'count', 'take', 'carries', 'draw'];
function stock(entry, err) {
  const table = section(entry, 'stock', err), state = section(entry, 'state', err), forms = section(entry, 'forms', err);
  for (const [name, s] of Object.entries(table)) {
    const p = `stock.${name}`;
    if (!IDENT.test(name)) err(p, 'a stock name is lower_snake_case');
    if (!isObj(s)) { err(p, 'a stock is an object: {"kind", "count", "take", "carries"}'); continue; }
    const {refill, ...keys} = s;
    if (refill !== undefined) err(`${p}.refill`, 'a stock fills again by a form, not a key: its take arms a world form by "timer", and that form sets the count');
    only(keys, STOCK_KEYS, p, err);
    if (entry.owner !== 'thing') err(p, 'a thing holds stock');
    if (!(typeof s.kind === 'string' && KIND.test(s.kind))) err(`${p}.kind`, 'the kind it yields, "namespace:name"');
    const f = state[s.count];
    if (!(typeof s.count === 'string' && isObj(f))) err(`${p}.count`, 'names a state field of this kind: how many are left');
    else if (!(f.type === 'int' && f.unit === 'count' && f.min === 0 && isInt(f.max) && f.max > 0 && isInt(f.default) && f.default >= 0 && f.default <= f.max)) err(`${p}.count`, `"${s.count}" is an int field in unit count with a min of 0 and a max above 0, its default within them: stock is a count and it runs out`);
    if (s.carries !== undefined && !(Array.isArray(s.carries) && s.carries.length > 0 && s.carries.length <= 4 && s.carries.every(c => typeof c === 'string' && IDENT.test(c)))) err(`${p}.carries`, 'one to four text fields of the yielded kind that come by reference from the world\'s library (a book\'s title and first page)');
    if (s.draw !== undefined) {
      if (!isObj(s.draw)) err(`${p}.draw`, 'what a copy holds where the world\'s stock file has no row for this kind: {"library": "books"}');
      else {
        only(s.draw, ['library'], `${p}.draw`, err);
        if (!(typeof s.draw.library === 'string' && IDENT.test(s.draw.library))) err(`${p}.draw.library`, 'the name of the library its rows come from');
        if (s.carries === undefined) err(`${p}.draw`, 'a draw gives the fields "carries" names, so this stock needs "carries"');
      }
    }
    const t = forms[s.take], tp = `${p}.take`;
    if (!(typeof s.take === 'string' && isObj(t))) { err(tp, 'names the form of this kind that takes one'); continue; }
    const needs = Array.isArray(t.needs) ? t.needs : [], effects = Array.isArray(t.effects) ? t.effects : [];
    if (t.starts !== 'act' || !(t.who === 'anyone' || t.who === 'holder')) err(tp, 'the take form is a Soul\'s act (starts "act") that anyone, or the holder, may do');
    if (!needs.some(n => n?.need === 'state' && n.field === s.count && isInt(n.at_least) && n.at_least >= 1)) err(tp, `the take form needs {"need": "state", "field": "${s.count}", "at_least": 1}: an empty stock refuses`);
    if (!needs.some(n => n?.need === 'hand' && n.free === true)) err(tp, 'the take form needs a free hand: {"need": "hand", "free": true}');
    const makes = effects.filter(e => e?.change === 'create');
    if (!(makes.length === 1 && makes[0].kind === s.kind && makes[0].into === 'actor_hand')) err(tp, `the take form makes one ${s.kind} into the actor's hand (a create into "actor_hand")`);
    if (effects.some(e => e?.change === 'set' && e.field === s.count)) err(tp, `the take form does not set "${s.count}": the engine lowers it by one in the same batch as the make`);
  }
}

/** The form that fills stock `name` from empty, as `kind:form`, or `null` (#8421): a Soul's act other than the take
 *  that raises its count (a letter posted, a book put back), a world form that raises it and that some form other than
 *  the take arms, or an act of another kind in `others` that moves some into a thing's field of that name (an angler's
 *  catch into a creel). A restock that only the take arms never starts from empty: a copy at 0 is never taken from, so
 *  it is never restocked. */
export function refillFromEmpty(entry, name, others = []) {
  const s = entry?.stock?.[name];
  const forms = isObj(entry?.forms) ? entry.forms : {};
  if (!isObj(s)) return null;
  const raises = (f) => (Array.isArray(f?.effects) ? f.effects : []).some((e) =>
    (e?.change === 'set' && e.field === s.count && ((isInt(e.to) && e.to > 0) || (isInt(e.by) && e.by > 0))) ||
    (e?.change === 'transfer' && e.into === 'this' && (e.into_field ?? e.field) === s.count));
  const arms = (g, form) => (Array.isArray(g?.effects) ? g.effects : []).some((e) => e?.change === 'timer' && e.form === form);
  for (const [fname, f] of Object.entries(forms).sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0))) {
    if (fname === s.take || !raises(f)) continue;
    if (f.starts === 'act') return `${entry.kind}:${fname}`;
    if (f.starts === 'timer' && Object.entries(forms).some(([gname, g]) => gname !== s.take && gname !== fname && arms(g, fname))) return `${entry.kind}:${fname}`;
  }
  for (const other of others) {
    if (!isObj(other?.forms) || other.kind === entry.kind) continue;
    for (const [fname, f] of Object.entries(other.forms)) {
      if (f?.starts !== 'act') continue;
      const into = (Array.isArray(f.effects) ? f.effects : []).some((e) => e?.change === 'transfer' && e.into !== 'this' && isObj(e.into) && (e.into_field ?? e.field) === s.count);
      if (into) return `${other.kind}:${fname}`;
    }
  }
  return null;
}

/** What a container lists as its stock: [{stock, kind, count, carries}] once the count may be read, else `null`. A kind
 *  whose count is a closed field shows it only once it is opened (Engine v2 E22); a shelf or a stall is always open.
 *  `fields` is the thing's state by field name. */
export function stockOf(entry, {fields = {}, opened = false} = {}) {
  const hidden = new Set(isObj(entry?.closed) && Array.isArray(entry.closed.fields) ? entry.closed.fields : []);
  const out = [];
  for (const [name, s] of Object.entries(entry?.stock ?? {})) {
    if (hidden.has(s.count) && !opened) return null;
    out.push({stock: name, kind: s.kind, count: s.count in fields ? fields[s.count] : entry.state[s.count].default, carries: s.carries ?? []});
  }
  return out;
}

/** Taking one from stock `name`: refused as `closed` (not opened) or `empty` (the count is 0), with a reason in words; else
 *  the generic changes of one batch (contract T6): one thing made into the hand and the count lowered by one, so nothing
 *  is made from nothing. `made` is the new node's id, `receipt` the act's. */
export function takeStock(entry, {name, fields = {}, opened = false, receipt, hand = 'hand'}) {
  const s = entry?.stock?.[name];
  if (!s) return {ok: false, code: 'no_such_stock', reason: `${entry?.kind} holds no stock called "${name}"`};
  if (stockOf(entry, {fields, opened}) === null) return {ok: false, code: 'closed', reason: `${entry.kind} is closed; open it to take from it`};
  const left = s.count in fields ? fields[s.count] : entry.state[s.count].default;
  if (left < 1) return {ok: false, code: 'empty', reason: `${entry.kind} is empty: no ${s.kind} is left`};
  const made = `${receipt}.0`;
  return {ok: true, made, carries: s.carries ?? [], changes: [
    {change: 'create', node: made, kind: s.kind, to: {hand}},
    {change: 'set', field: s.count, n: entry.state[s.count].n, to: left - 1, by: -1}], event: s.take};
}


/** Areas (SA-D6, #2861): what a kind says about resting on it, or about a part of its surroundings, where its shape cannot.
 *  Engine v2 E3 (#2777) reads a declared area first, then surfaces, then shape, so a kind writes an area only where shape
 *  gives the wrong answer or none: a bed is for lying and sitting on its edge, a piano is never lain on (its bench slot seats the pianist), a tree has shade.
 *  An area may carry `allows` (posture -> `on` the thing or on its `edge`), `forbids` (postures, by name), `takes` (kinds of
 *  thing that may be set down on it, Engine v2 E4) and a place: `at_mm` and `radius_mm`, whole millimetres in the thing's
 *  own frame, a named part of its surroundings a body can be sent to (`walk_to`). The spot a body or thing gets is the
 *  engine's choice. An area that only repeats what the kind's slots already say is refused. */
export const REST_POSTURES = Object.freeze(['sit', 'lie', 'stand', 'lean']);
export const REST_WHERE = Object.freeze(['on', 'edge']);
export const AREA_KEYS = ['allows', 'forbids', 'takes', 'at_mm', 'radius_mm'];
export const AREA_REACH_MM = 20000;
function areas(entry, err) {
  const table = section(entry, 'areas', err), points = section(entry, 'points', err), slots = section(entry, 'slots', err);
  const slotList = Object.values(slots).filter(isObj);
  for (const [name, a] of Object.entries(table)) {
    const p = `areas.${name}`;
    if (name in points || name in slots) err(p, `"${name}" is already a ${name in points ? 'point' : 'slot'}; a part's name is used once`);
    if (!isObj(a)) { err(p, 'an area is an object: {"allows", "forbids", "takes", "at_mm", "radius_mm"}'); continue; }
    only(a, AREA_KEYS, p, err);
    if (!(entry.owner === 'thing' || entry.owner === 'place')) err(p, 'a thing or a place declares areas');
    const allows = isObj(a.allows) ? a.allows : {}, forbids = Array.isArray(a.forbids) ? a.forbids : [], takes = Array.isArray(a.takes) ? a.takes : [];
    const placed = a.at_mm !== undefined || a.radius_mm !== undefined;
    if (a.allows !== undefined) {
      if (!isObj(a.allows) || !Object.keys(a.allows).length) err(`${p}.allows`, 'a table of posture to where, never empty');
      else for (const [k, w] of Object.entries(a.allows)) {
        if (!REST_POSTURES.includes(k)) err(`${p}.allows.${k}`, `a posture, one of ${REST_POSTURES.join(', ')}`);
        else if (!REST_WHERE.includes(w)) err(`${p}.allows.${k}`, `where, one of ${REST_WHERE.join(', ')}`);
      }
    }
    if (a.forbids !== undefined) {
      if (!Array.isArray(a.forbids) || !a.forbids.length || !a.forbids.every(k => REST_POSTURES.includes(k) || FORBIDDABLE.includes(k)) || new Set(a.forbids).size !== a.forbids.length) err(`${p}.forbids`, `one or more different names of ${[...REST_POSTURES, ...FORBIDDABLE].join(', ')}`);
      else for (const k of forbids) {
        if (k in allows) err(`${p}.forbids`, `"${k}" is both admitted and forbidden`);
        if (slotList.some(s => s.admits === 'body' && s.posture === k)) err(`${p}.forbids`, `"${k}" is forbidden, but a slot of this kind seats a body in that posture`);
      }
    }
    if (a.takes !== undefined && !(Array.isArray(a.takes) && a.takes.length && a.takes.every(k => typeof k === 'string' && KIND.test(k)))) err(`${p}.takes`, 'one or more kinds, "namespace:name": what may be set down on it');
    if (placed) {
      vec(a.at_mm, `${p}.at_mm`, err);
      if (Array.isArray(a.at_mm) && a.at_mm.some(v => isInt(v) && Math.abs(v) > AREA_REACH_MM)) err(`${p}.at_mm`, `within ${AREA_REACH_MM} mm of the thing, in its own frame`);
      if (!(isInt(a.radius_mm) && a.radius_mm > 0 && a.radius_mm <= AREA_REACH_MM)) err(`${p}.radius_mm`, `a place has a radius, whole millimetres from 1 to ${AREA_REACH_MM}`);
    }
    if (!placed && !Object.keys(allows).length && !forbids.length && !takes.length) { err(p, 'an area says something: allows, forbids, takes, or a place (at_mm and radius_mm)'); continue; }
    // Repeating what the slots say adds nothing: no place, no forbid, and every posture and kind already a slot's.
    const restRepeats = Object.entries(allows).every(([k, w]) => w === 'on' && slotList.some(s => s.admits === 'body' && s.posture === k));
    const takesRepeat = takes.every(k => slotList.some(s => s.admits === 'thing' && (!s.kinds || s.kinds.includes(k))));
    if (!placed && !forbids.length && restRepeats && takesRepeat) err(p, 'only repeats what the slots of this kind already say; leave the area out');
  }
}

/** How a kind moves and how long it lasts loose (SA-F10, #2882; sections 18 and 19). One closed list, shared with Engine v2 E5
 *  (#2778): `one_hand` and `two_hands` are carried, `pushed_by_one` and `wheeled` are pushed by one Soul, `two_souls` needs
 *  two (Engine v2 B9), `fixed` does not move. `loose`: how long a thing lasts once nobody holds or owns it, Engine v2 F10
 *  (#2773): `{"ever": true}` or `{"us": <microseconds>}`; owned, or in a slot, a thing lasts. */
/** What a kind of ground cover is (#8371): `plants` grown over an outline (a meadow, a wood, reeds) or `ground` laid on
 *  one (a lawn, sand, gravel). A client and the page read it from the kind, never from its name. */
export const COVERS = Object.freeze(['plants', 'ground']);
/** The most palettes a kind of ground cover names, and the form of one: a ground palette's name. */
export const COVER_PALETTES_MOST = 8;
const PALETTE_WORD = /^[a-z][a-z0-9_-]{0,31}$/;
/** Section 25, `ground`: `{"cover": plants | ground, "palettes"?: [palette, ...]}`, the ground palettes whose own
 *  ground the kind lays (none: no palette lays it). A thing or a place laid or grown over an outline. */
function ground(entry, err) {
  const g = entry.ground;
  if (g === undefined) return;
  if (entry.owner !== 'thing' && entry.owner !== 'place') return err('ground', 'a thing or a place is ground cover, not a body\'s family');
  if (!isObj(g)) return err('ground', `an object: {"cover": one of ${COVERS.join(', ')}, "palettes"?: [names]}`);
  only(g, ['cover', 'palettes'], 'ground', err);
  if (!COVERS.includes(g.cover)) err('ground.cover', `what it is as cover, one of ${COVERS.join(', ')}`);
  if (g.palettes !== undefined) {
    const p = g.palettes;
    if (!Array.isArray(p) || !p.length || p.length > COVER_PALETTES_MOST || !p.every((x) => typeof x === 'string' && PALETTE_WORD.test(x)) || new Set(p).size !== p.length) {
      err('ground.palettes', `the ground palettes it lays: 1 to ${COVER_PALETTES_MOST} lower-case names, none twice (leave it out when no palette lays it)`);
    }
  }
}

/** Section 12, `roams` (#10179): a thing the world itself moves. It wanders round where a creator puts it and makes way
 *  for everybody: `within_mm` how far from there it goes, `speed_mm_s` how fast it walks, `hurry_mm_s` how fast it gets out
 *  of somebody's way (left out: twice as fast), `rest_us` its shortest and its longest rest, and `body` the released body
 *  it is drawn with (left out: its own look). It is a thing: it has no mind and nobody can tell it what to do. */
export const ROAMS = Object.freeze({within_mm: [1_000, 30_000], speed_mm_s: [50, 1_200], hurry_mm_s: [50, 2_400], rest_us: [2_000_000, 120_000_000]});
/** How a thing lies in a water it is put into (#12300): so far under the surface, never in the bed (replica::kinds::in_water). */
function inWater(entry, err) {
  const w = entry.in_water;
  if (w === undefined) return;
  if (!isObj(w)) { err('in_water', 'an object: {"under_mm": how far under the surface it lies}'); return; }
  only(w, ['under_mm'], 'in_water', err);
  if (!(isInt(w.under_mm) && w.under_mm >= 0 && w.under_mm <= 10000)) err('in_water.under_mm', 'how far under the surface it lies, a whole number of mm, 0 to 10000');
  if (entry.owner !== 'thing') err('owner', 'what lies in a water is a thing');
  for (const word of ['vehicle', 'ride', 'roams', 'building']) if (entry[word] !== undefined) err('in_water', `not together with a ${word} section`);
}

/** The longest side such a thing may have: it walks where a grown body may, and is no wider. */
export const ROAMS_SIDE_MOST_MM = 1_500;
function roams(entry, err) {
  const r = entry.roams;
  if (r === undefined) return;
  if (entry.owner !== 'thing') return err('roams', 'a thing wanders; a body goes where its Soul sends it');
  if (!isObj(r)) return err('roams', 'an object: {"within_mm", "speed_mm_s", "hurry_mm_s"?, "rest_us": [shortest, longest], "body"?}');
  only(r, ['within_mm', 'speed_mm_s', 'hurry_mm_s', 'rest_us', 'body'], 'roams', err);
  const inside = (v, [least, most]) => isInt(v) && v >= least && v <= most;
  const says = {within_mm: 'how far from where it was put it goes, whole millimetres', speed_mm_s: 'how fast it walks, whole millimetres a second', hurry_mm_s: 'how fast it makes way, whole millimetres a second'};
  for (const [k, what] of Object.entries(says)) {
    if (k === 'hurry_mm_s' && r[k] === undefined) continue;
    if (!inside(r[k], ROAMS[k])) err(`roams.${k}`, `${what}, ${ROAMS[k].join(' to ')}`);
  }
  if (isInt(r.hurry_mm_s) && r.hurry_mm_s < r.speed_mm_s) err('roams.hurry_mm_s', 'no slower than it walks');
  const rest = r.rest_us;
  if (!(Array.isArray(rest) && rest.length === 2 && rest.every((v) => inside(v, ROAMS.rest_us)) && rest[0] <= rest[1]))
    err('roams.rest_us', `its shortest and its longest rest, microseconds, ${ROAMS.rest_us.join(' to ')}`);
  // Its walk is laid out ten minutes at a time: the longest way there and back, and a rest, fit in half of that.
  else if (r.within_mm > 0 && r.speed_mm_s > 0 && 4 * (r.within_mm / r.speed_mm_s) + rest[1] / 1e6 > 300)
    err('roams.speed_mm_s', 'too slow for how far it goes: twice across and back, and its longest rest, take more than five minutes');
  if (r.body !== undefined && !(typeof r.body === 'string' && /^[a-z][a-z0-9_]*$/.test(r.body))) err('roams.body', 'the name of a released body');
  const sides = entry.geometry?.bounds_mm;
  if (!(Array.isArray(sides) && sides.length === 3 && sides.every((v) => isInt(v) && v > 0) && Math.max(sides[0], sides[2]) <= ROAMS_SIDE_MOST_MM))
    err('geometry.bounds_mm', `a thing that wanders says how large it is, no longer or wider than ${ROAMS_SIDE_MOST_MM} mm`);
  if (entry.geometry?.solids_mm !== undefined) err('geometry.solids_mm', 'a thing that wanders stands in nobody\'s way: leave it out');
  for (const k of ['slots', 'children', 'vehicle', 'ride']) if (entry[k] !== undefined) err(k, 'a thing that wanders has none: nothing is put on it');
  if (entry.motion?.how !== 'fixed') err('motion.how', 'fixed: nobody carries or pushes a thing that wanders');
}

/** What may begin a reaction and what one may do: one closed list with the engine and the check gate's own check of the
 *  released kinds (packages/form-rules/src/reactions.ts, which also finds reactions that would set each other off). */
export const REACTIONS = JSON.parse(readFileSync(new URL('../../content/reactions.json', import.meta.url), 'utf8'));
/** Section 28, `reactions` (SA-F15, #2853; #11548): what the thing begins by itself, each `{"when", "needs"?, "do"}`. The
 *  world does one as an act of its own (`who: "world"`) of the reaction's name, so its needs and its changes are checked
 *  as such an act's. It changes its own thing and nothing else, as `replica::kinds::reactions` reads it. */
function reactions(entry, ctx, err) {
  const all = entry.reactions;
  if (all === undefined) return;
  if (!isObj(all)) return err('reactions', 'an object, each {"when", "needs", "do"} by its name');
  if (Object.keys(all).length > REACTIONS.most) err('reactions', `${REACTIONS.most} at most`);
  for (const [name, r] of Object.entries(all)) {
    const p = `reactions.${name}`;
    if (!IDENT.test(name)) err(p, 'a name is lower_snake_case');
    if (name in ctx.forms) err(p, 'one of its acts has this name; give the reaction another');
    else if (Object.hasOwn(REACTIONS.names_taken, name)) err(p, `the name "${name}" is taken: ${REACTIONS.names_taken[name]}; next: give the reaction another`);
    if (!isObj(r)) { err(p, 'an object: {"when", "needs", "do"}'); continue; }
    only(r, ['when', 'needs', 'do'], p, err);
    begins(r.when, `${p}.when`, ctx, err);
    (Array.isArray(r.needs) ? r.needs : []).forEach((n, i) => {
      if (!REACTIONS.needs.includes(n?.need) || n.end !== undefined) err(`${p}.needs.${i}`, `nobody does a reaction, so it needs only what is so of the thing: ${REACTIONS.needs.join(', ')}`);
    });
    if (!(Array.isArray(r.do) && r.do.length > 0)) { err(`${p}.do`, 'a list of one change or more'); continue; }
    const effects = r.do.map((e, i) => {
      const at = `${p}.do.${i}`, def = isObj(e) ? REACTIONS.effects[e.change] : undefined;
      if (!def) { err(`${at}.change`, `a reaction changes the thing it is written on and nothing else: ${Object.keys(REACTIONS.effects).join(', ')}`); return null; }
      if (e.target !== undefined && e.target !== 'this') err(`${at}.target`, 'a reaction changes its own thing; next: write one on the other thing that begins on "near_changed" or "linked_changed"');
      only(e, ['change', 'target', 'event', ...def.takes, ...(def.may ?? [])], at, err);
      const {type, min, max} = ctx.state[e.field] ?? {};
      if (e.change === 'set' && isInt(e.to) && (e.to < min || e.to > max)) err(`${at}.to`, `a value written out that "${e.field}" may hold`);
      if (def.types.length && !def.types.includes(type)) { err(`${at}.field`, `"${e.change}" is of a field of this kind of the type ${def.types.join(', ')}`); return null; }
      const {target, per_s: rate, ...kept} = {event: name, ...e};
      return e.change === 'rate' ? {...kept, change: 'set', rate} : kept;
    });
    // (its changes stand under `do`; one refused above is not looked at again)
    const own = (path, why) => {
      const i = path.startsWith(`${p}.effects.`) ? path.slice(p.length + 9).split('.')[0] : undefined;
      if (i === undefined || effects[i] !== null) err(i === undefined ? path : path.replace('.effects.', '.do.'), why);
    };
    form({who: 'world', starts: 'timer', needs: r.needs ?? [], steps: [], effects}, p, ctx, own);
  }
}

/** What begins a reaction, its `when`, `w` at `p`. */
function begins(w, p, ctx, err) {
  if (!isObj(w)) return err(p, 'what begins it: {"on", ...}');
  const def = REACTIONS.triggers[w.on], runs = REACTIONS.world_runs;
  if (!def || !runs.includes(w.on)) return err(`${p}.on`, `the world runs ${runs.join(', ')}`);
  only(w, ['on', ...def.takes, ...(def.may ?? []), ...(def.carries_value ? REACTIONS.filters : [])], p, err);
  for (const k of ['within_mm', 'at_least']) {
    const [least, most] = REACTIONS[k];
    if ((w[k] !== undefined || (k === 'within_mm' && (def.takes.includes(k) || def.may?.includes(k)))) && !(isInt(w[k]) && w[k] >= least && w[k] <= most)) err(`${p}.${k}`, `a whole number from ${least} to ${most}`);
  }
  if (w.on === 'gestured' && !(typeof w.gesture === 'string' && w.gesture)) err(`${p}.gesture`, 'the move somebody makes, as "wave"');
  if (w.on === 'near_changed' && !(typeof w.kind === 'string' && KIND.test(w.kind.split('@')[0]))) err(`${p}.kind`, 'a kind, "namespace:name"');
  if (w.on === 'linked_changed' && ctx.links[w.link]?.from !== 'thing') err(`${p}.link`, 'names a link of this kind declared "from": "thing"');
  if (w.on === 'unlinked' && !(Array.isArray(w.links) && w.links.length > 0 && w.links.every((l) => typeof l === 'string' && Object.hasOwn(ctx.links, l)))) err(`${p}.links`, `a list of links of this kind: ${Object.keys(ctx.links).join(', ')}`);
  if (!def.carries_value) return;
  const own = w.on === 'changed', plain = ['bool', 'enum', 'int', 'duration'];
  const looks = own ? Object.keys(ctx.state).filter((f) => plain.includes(ctx.state[f]?.type)) : def.fields;
  if (!(typeof w.field === 'string' && (looks?.includes(w.field) ?? true))) { err(`${p}.field`, looks ? `one of ${looks.join(', ')}` : 'the field it looks at'); return; }
  const values = own ? ctx.state[w.field].values : def.values?.[w.field];
  for (const k of REACTIONS.filters) {
    if (w[k] === undefined) continue;
    if (!['boolean', 'string'].includes(typeof w[k]) && !isInt(w[k])) err(`${p}.${k}`, 'a flag, a whole number or a name');
    else if (typeof w[k] === 'string' && looks && !values?.includes(w[k])) err(`${p}.${k}`, `${w.field} is never "${w[k]}"${values ? `; it is one of ${values.join(', ')}` : ''}`);
  }
}

export const MOTIONS = Object.freeze(['one_hand', 'two_hands', 'pushed_by_one', 'two_souls', 'wheeled', 'fixed']);
export const CARRIED = Object.freeze({one_hand: 1, two_hands: 2});
export const PUSHED = Object.freeze({pushed_by_one: 1, wheeled: 1, two_souls: 2});
/** The six things any thing allows are forms of the body's own family (SA-G3), so a kind writes none of them. */
export const BASE_FORMS = Object.freeze(['go_to', 'look_at', 'point', 'touch', 'lean_on', 'wait_by']);
/** A kind forbids one by name in an area's `forbids`: leaning is the posture `lean`; the others by their form's name. */
export const FORBIDDABLE = Object.freeze(['go_to', 'look_at', 'point', 'touch', 'wait_by']);
function motion(entry, err) {
  if (entry.motion !== undefined) {
    const m = entry.motion;
    if (entry.owner !== 'thing') err('motion', 'a thing says how it moves');
    else if (!isObj(m)) err('motion', `an object: {"how": one of ${MOTIONS.join(', ')}}`);
    else { only(m, ['how'], 'motion', err); if (!MOTIONS.includes(m.how)) err('motion.how', `how it moves, one of ${MOTIONS.join(', ')}`); }
  }
  if (entry.loose !== undefined) {
    const l = entry.loose;
    if (entry.owner !== 'thing') err('loose', 'a thing says how long it lasts loose');
    else if (!isObj(l)) err('loose', 'an object: {"ever": true} or {"us": <microseconds>}');
    else {
      only(l, ['ever', 'us'], 'loose', err);
      if ((l.ever === undefined) === (l.us === undefined)) err('loose', 'says exactly one of "ever": true, or "us": whole microseconds');
      else if (l.ever !== undefined && l.ever !== true) err('loose.ever', 'true: it lasts for ever');
      else if (l.us !== undefined && !(isInt(l.us) && l.us > 0)) err('loose.us', 'whole microseconds above zero');
    }
  }
}

/** Whether a body may carry, or push, a copy of this kind, by how the kind moves. A refusal names how it moves. */
export function moveBy(entry, {act, souls = 1}) {
  const how = entry?.motion?.how;
  if (!MOTIONS.includes(how)) return {ok: false, code: 'unsaid', how: null, reason: `${entry?.kind} does not say how it moves`};
  if (act === 'carry') return how in CARRIED ? {ok: true, how, hands: CARRIED[how]} : {ok: false, code: 'moves_by', how, reason: `${entry.kind} is ${how}: it moves that way, not carried`};
  if (act === 'push') {
    if (!(how in PUSHED)) return {ok: false, code: 'moves_by', how, reason: `${entry.kind} is ${how}: it moves that way, not pushed`};
    return souls >= PUSHED[how] ? {ok: true, how, souls: PUSHED[how]} : {ok: false, code: 'souls', how, reason: `${entry.kind} is ${how}: it takes ${PUSHED[how]} Souls, not ${souls}`};
  }
  return {ok: false, code: 'unknown_act', how, reason: `"${act}" is neither carry nor push`};
}

/** Whether a body may do one of the six base forms on a copy of this kind: allowed unless an area of the kind forbids it by
 *  name (leaning is `lean`). The form is the body's own, so the kind writes nothing for the rest. */
export function allowsBase(entry, form) {
  if (!BASE_FORMS.includes(form)) return {ok: false, code: 'not_base', reason: `"${form}" is not one of ${BASE_FORMS.join(', ')}`};
  const name = form === 'lean_on' ? 'lean' : form;
  for (const [area, a] of Object.entries(entry?.areas ?? {})) if (Array.isArray(a?.forbids) && a.forbids.includes(name)) return {ok: false, code: 'forbidden', name, area, reason: `${entry.kind} forbids "${name}" (area ${area})`};
  return {ok: true};
}

function speed(v, path, err) {
  if (!(isInt(v.speed_mm_s) && v.speed_mm_s > 0 && v.speed_mm_s <= FASTEST_MM_S)) err(`${path}.speed_mm_s`, `its speed in whole millimetres per second, above zero and ${FASTEST_MM_S} at most`);
  if (!VEHICLE_GROUNDS.includes(v.ground)) err(`${path}.ground`, `the ground it may cross, one of ${VEHICLE_GROUNDS.join(', ')}`);
  else if (path === 'vehicle' && v.ground === 'air') err(`${path}.ground`, 'air is for a ride on a track (a cable, a flight); nobody steers through it');
}

/** A vehicle: a thing a Soul sits in or on and steers. Whoever holds the drive seat steers; the engine owns the motion. */
function vehicle(entry, err) {
  const v = entry.vehicle, slots = isObj(entry.slots) ? entry.slots : {}, forms = isObj(entry.forms) ? entry.forms : {};
  if (!isObj(v)) { err('vehicle', 'an object: {"drive", "steer", "speed_mm_s", "ground"}'); return; }
  only(v, ['drive', 'steer', 'speed_mm_s', 'turn_mm', 'ground'], 'vehicle', err);
  if (entry.owner !== 'thing') err('owner', 'a vehicle is a thing');
  if (!Array.isArray(entry.geometry?.bounds_mm)) err('geometry.bounds_mm', 'a vehicle says its size: the bounds');
  speed(v, 'vehicle', err);
  if (v.turn_mm !== undefined && !(isInt(v.turn_mm) && v.turn_mm > 0 && v.turn_mm <= WIDEST_TURN_MM && v.ground === 'level')) err('vehicle.turn_mm', `on level ground only: the radius of its tightest bend in whole millimetres, above zero and ${WIDEST_TURN_MM} at most`);
  const d = slots[v.drive];
  if (!(typeof v.drive === 'string' && isObj(d) && d.admits === 'body' && d.posture === 'sit' && d.most === 1)) err('vehicle.drive', 'names a slot of this kind that admits one body, sitting: the drive seat');
  const f = forms[v.steer];
  if (!(typeof v.steer === 'string' && isObj(f))) err('vehicle.steer', 'names the form of this kind that steers it');
  else {
    if (f.who !== 'holder') err('vehicle.steer', 'the steering form is for the holder of the drive seat: who is "holder"');
    if (!(Array.isArray(f.steps) && f.steps.some(s => s?.step === 'move'))) err('vehicle.steer', 'the steering form has a move step (its motion is the engine\'s)');
  }
}

/** How long a line stands at a stop at least, ms: a rider crosses to it in two seconds, or off it (sim's `CROSSING`). */
const LINE_STANDS_MS = 5000;
/** How long any other ride stands at a stop at most, ms. */
const STANDS_MOST_MS = 600_000;
/** The most points a ride there and back passes between its two stops (`ride.way_mm`). */
const WAY_MOST = 64;

/** A ride's line (#10182): its stops lie apart in the world, so the whole thing goes from one to the next with its riders. */
function line(entry, r, slots, points, err) {
  if (!isObj(r.line)) { err('ride.line', 'an object: {"along", "calls_at", "stands_ms", "waits_ms"}'); return; }
  only(r.line, ['along', 'calls_at', 'hauls', 'driver', 'stands_ms', 'waits_ms'], 'ride.line', err);
  const d = slots[r.line.driver];
  if (r.line.driver !== undefined && !(typeof r.line.driver === 'string' && isObj(d) && d.admits === 'body' && d.posture === 'sit' && d.most === 1 && d.by_name === true)) err('ride.line.driver', 'names a slot of this kind that admits one body, sitting, and that the world gives to nobody unasked (by_name): it goes only while somebody sits there');
  const kinds = (k, what) => {
    const v = r.line[k];
    if (!Array.isArray(v) || !v.length || v.some(n => typeof n !== 'string' || !/^[a-z][a-z0-9_]*:[a-z][a-z0-9_]*$/.test(n)) || new Set(v).size !== v.length) err(`ride.line.${k}`, `one or more kinds of ${what}, each once, as "eden:<name>"`);
  };
  kinds('along', 'drawn way it goes along');
  kinds('calls_at', 'thing it stops at, beside that way');
  if (r.line.hauls !== undefined) kinds('hauls', 'thing it takes with it, coupled behind it');
  if (!(isInt(r.line.stands_ms) && r.line.stands_ms >= LINE_STANDS_MS)) err('ride.line.stands_ms', `how long it stands at each stop, whole milliseconds, ${LINE_STANDS_MS} or more: a rider crosses in two seconds`);
  if (!(isInt(r.line.waits_ms) && r.line.waits_ms >= 0)) err('ride.line.waits_ms', 'how long at most it waits at a stop for one who is on the way to it, whole milliseconds');
  if (r.turn_mm !== undefined && !(isInt(r.turn_mm) && r.turn_mm > 0 && r.turn_mm <= WIDEST_TURN_MM)) err('ride.turn_mm', `the radius of the tightest circle it turns on, whole millimetres above zero and ${WIDEST_TURN_MM} at most`);
  if (r.ground === 'air') err('ride.ground', 'a line goes along a drawn way: over the ground or on water');
  if (typeof r.returns !== 'boolean') err('ride.returns', 'true if it goes to the end of its way and back without turning round (or round a way that closes), false if its way is a round');
  // Its stops stand on the side its riders step off to: all the places a body takes in it have their stand points there.
  const bodies = Object.entries(slots).filter(([, s]) => s?.admits === 'body');
  const sides = new Set(bodies.map(([, s]) => Math.sign(points[s.stand]?.at_mm?.[0] ?? 0)));
  // What hauls others runs on a way nobody else drives on: its riders may step off to both sides, and a stop stands on either.
  if (sides.has(0) || !(sides.size === 1 || (r.line.hauls && sides.size === 2))) err('ride.seats', 'the stand points of a line\'s seats are all on one side of it: its stops stand there (one that hauls others may have them on both)');
  if (Array.isArray(r.seats)) for (const [n] of bodies) if (!r.seats.includes(n)) err('ride.seats', `names every slot a body takes in it: "${n}" goes along too`);
}

/** A ride: a set trip between stops, as a ride on a track (Engine v2 N12). Nobody steers; it may go across and back. */
function ride(entry, err) {
  const r = entry.ride, slots = isObj(entry.slots) ? entry.slots : {}, points = isObj(entry.points) ? entry.points : {}, forms = isObj(entry.forms) ? entry.forms : {};
  if (!isObj(r)) { err('ride', 'an object: {"seats", "stops", "returns", "start", "speed_mm_s", "ground"}, or with a "line" for stops that lie apart'); return; }
  only(r, r.line === undefined ? ['seats', 'stops', 'way_mm', 'returns', 'start', 'speed_mm_s', 'stands_ms', 'ground'] : ['seats', 'line', 'returns', 'speed_mm_s', 'turn_mm', 'ground'], 'ride', err);
  if (entry.owner !== 'thing') err('owner', 'a ride is a thing');
  if (!Array.isArray(entry.geometry?.bounds_mm)) err('geometry.bounds_mm', 'a ride says its size: the bounds');
  speed(r, 'ride', err);
  if (!Array.isArray(r.seats) || !r.seats.length) err('ride.seats', 'a list of slots that admit a body');
  else r.seats.forEach((n, i) => { if (!(slots[n]?.admits === 'body')) err(`ride.seats.${i}`, 'names a slot of this kind that admits a body'); });
  if (r.line !== undefined) { line(entry, r, slots, points, err); return; }
  if (!Array.isArray(r.stops) || r.stops.length < 2) err('ride.stops', 'two or more stand points, in the order of the trip');
  else r.stops.forEach((n, i) => { if (points[n]?.role !== 'stand') err(`ride.stops.${i}`, 'names a point of this kind whose role is stand'); });
  // #11661: where it goes between its two stops, when not straight (a cable car's rope)
  if (r.way_mm !== undefined && !(r.returns === true && Array.isArray(r.stops) && r.stops.length === 2 && Array.isArray(r.way_mm) && r.way_mm.length > 0 && r.way_mm.length <= WAY_MOST
    && r.way_mm.every(q => Array.isArray(q) && q.length === 3 && q.every(isInt)))) err('ride.way_mm', `a ride there and back between two stops only: 1 to ${WAY_MOST} points it passes from the first to the last, each [x, y, z] in whole millimetres in the thing's frame, where one would stand if it stopped there`);
  if (typeof r.returns !== 'boolean') err('ride.returns', 'true if the trip goes back the way it came, false if it ends at the last stop');
  if (r.stands_ms !== undefined && !(isInt(r.stands_ms) && r.stands_ms >= LINE_STANDS_MS && r.stands_ms <= STANDS_MOST_MS)) err('ride.stands_ms', `how long it stands at each stop, whole milliseconds, ${LINE_STANDS_MS} to ${STANDS_MOST_MS}`);
  const f = forms[r.start];
  if (!(typeof r.start === 'string' && isObj(f) && f.starts === 'act')) err('ride.start', 'names the form of this kind that an actor starts the trip with');
}

/** A rider stepping off a vehicle or a ride at `spot` (one of SPOTS), `moving` or not. Getting on and off is only while it
 *  stands still, and only where the rider could stand or swim. Refused with a code, `moving` or `no_footing`, and a reason naming the spot. */
export function dismount(entry, {moving, spot}) {
  if (!isObj(entry?.vehicle) && !isObj(entry?.ride)) return {ok: false, code: 'not_a_vehicle', reason: `${entry?.kind} is neither a vehicle nor a ride`};
  if (!SPOTS.includes(spot)) return {ok: false, code: 'unknown_spot', reason: `"${spot}" is not one of ${SPOTS.join(', ')}`};
  if (moving) return {ok: false, code: 'moving', reason: `${entry.kind} is moving; getting off is only while it stands still`};
  if (!SPOTS_STAND.includes(spot) && !SPOTS_SWIM.includes(spot)) return {ok: false, code: 'no_footing', reason: `a rider could not stand or swim at ${spot}`};
  return {ok: true};
}

/** A row of places: the slots that name one `row` are ordered by `place`; a row of two or more names its ends. */
function rows(slots, err) {
  const by = {};
  for (const [name, s] of Object.entries(slots)) {
    if (!isObj(s)) continue;
    const p = `slots.${name}`;
    if (s.row === undefined) { for (const k of ['place', 'end']) if (s[k] !== undefined) err(`${p}.${k}`, 'only a slot in a row has one; name its row'); continue; }
    if (!(typeof s.row === 'string' && IDENT.test(s.row))) { err(`${p}.row`, 'a row is named in lower_snake_case'); continue; }
    if (!(isInt(s.place) && s.place > 0)) err(`${p}.place`, 'where it is in its row, counting from 1 at the first end, a whole number above zero');
    if (s.end !== undefined && !ROW_ENDS.includes(s.end)) err(`${p}.end`, `must be one of ${ROW_ENDS.join(', ')}`);
    (by[s.row] ??= []).push([name, s]);
  }
  for (const [row, list] of Object.entries(by)) {
    const nums = list.map(([, s]) => s.place).filter(isInt);
    for (const [name, s] of list) if (isInt(s.place) && nums.indexOf(s.place) !== nums.lastIndexOf(s.place)) err(`slots.${name}.place`, `place ${s.place} is used twice in row "${row}"`);
    if (list.length < 2) continue;
    const lo = Math.min(...nums), hi = Math.max(...nums);
    for (const [name, s] of list) {
      const want = s.place === lo ? 'first' : s.place === hi ? 'last' : undefined;
      if (s.end !== want) err(`slots.${name}.end`, want ? `the ${want === 'first' ? 'lowest' : 'highest'} place of row "${row}" names its end: "${want}"` : `a place in the middle of row "${row}" names no end`);
    }
  }
}

/** A place's `joins` (E101.1): each names another place of this plan, `to`, and may name this place's part's join
 *  point, `own`, and the other's, `its`. What the points are is checked against the kinds (joinErrors). */
function placeJoins(name, joins, slots, p, err) {
  if (!Array.isArray(joins) || joins.length === 0) { err(`${p}.joins`, 'a list of the joins this place\'s part makes: {to, own, its}'); return; }
  joins.forEach((j, i) => {
    const q = `${p}.joins.${i}`;
    if (!isObj(j)) { err(q, 'a join is an object: {to, own, its}'); return; }
    only(j, ['to', 'own', 'its'], q, err);
    if (typeof j.to !== 'string' || !(j.to in slots) || j.to === name) err(`${q}.to`, `"${j.to}" is no other place of this plan`);
    for (const k of ['own', 'its']) if (j[k] !== undefined && !(typeof j[k] === 'string' && IDENT.test(j[k]))) err(`${q}.${k}`, 'names a join point, lower_snake_case');
  });
}

/** The joins of a plan's places checked against the kinds they name (E101.1), `kinds` a Map of kind -> entry. A point
 *  is looked for among the kinds a place admits; a join whose place, or the place it names, admits kinds none of which
 *  is loaded is refused, so a join is never passed unchecked. A place that names no kinds admits any thing: its points
 *  are not checked. Returns `{path, reason}` as validateEntry does. */
export function joinErrors(entry, kinds) {
  const errors = [], slots = isObj(entry?.slots) ? entry.slots : {};
  const kindsOf = s => (isObj(s) && Array.isArray(s.kinds) ? s.kinds : []).map(k => kinds.get(k)).filter(isObj);
  const point = (es, n) => es.map(e => e.points?.[n]).find(pt => isObj(pt) && pt.role === 'joint');
  const braced = es => es.some(e => Object.values(e.points ?? {}).some(pt => isObj(pt) && pt.role === 'joint' && typeof pt.brace === 'string'));
  for (const [name, s] of Object.entries(slots)) {
    if (!isObj(s) || !Array.isArray(s.joins)) continue;
    const mine = kindsOf(s);
    s.joins.forEach((j, i) => {
      const q = `slots.${name}.joins.${i}`, other = isObj(j) ? slots[j.to] : undefined;
      if (!isObj(other)) return;
      const theirs = kindsOf(other);
      for (const [place, s2, es] of [[name, s, mine], [j.to, other, theirs]]) if (Array.isArray(s2.kinds) && s2.kinds.length && !es.length) errors.push({path: q, reason: `"${place}" admits ${s2.kinds.join(', ')}, none of them loaded: load the kinds a plan joins to check it`});
      const own = mine.length && j.own !== undefined ? point(mine, j.own) : undefined, its = theirs.length && j.its !== undefined ? point(theirs, j.its) : undefined;
      if (mine.length && j.own !== undefined && !own) errors.push({path: `${q}.own`, reason: `"${j.own}" is no joint point of ${s.kinds.join(', ')}`});
      if (theirs.length && j.its !== undefined && !its) errors.push({path: `${q}.its`, reason: `"${j.its}" is no joint point of ${other.kinds.join(', ')}`});
      if (own && its && !(own.mates === its.connector && its.mates === own.connector)) errors.push({path: q, reason: `connectors do not mate: ${j.own} is ${own.connector} (mates ${own.mates}), ${j.its} is ${its.connector} (mates ${its.mates})`});
      if (theirs.length && braced(theirs)) {
        if (j.its === undefined) errors.push({path: `${q}.its`, reason: `${other.kinds.join(', ')} names braces: a join toward "${j.to}" names its join point, "its"`});
        else if (its && typeof its.brace !== 'string') errors.push({path: `${q}.its`, reason: `"${j.its}" of ${other.kinds.join(', ')} names no brace; a join toward a kind with braces meets a point that names one`});
      }
    });
  }
  return errors;
}

/** What one line hauls runs no line of its own (#10182), `kinds` a Map of kind -> entry: it goes where the first one takes it.
 *  Asked from both sides, so whichever of the two is written later is refused. Returns `{path, reason}` as validateEntry does. */
export function haulErrors(entry, kinds) {
  const line = e => isObj(e?.ride) && isObj(e.ride.line) ? e.ride.line : undefined;
  const hauls = e => Array.isArray(line(e)?.hauls) ? line(e).hauls : [];
  if (!line(entry)) return [];
  const errors = hauls(entry).filter(k => k === entry.kind || line(kinds.get(k)))
    .map(k => ({path: 'ride.line.hauls', reason: `"${k}" runs a line of its own: what a line hauls has none`}));
  for (const [k, e] of kinds) if (k !== entry.kind && hauls(e).includes(entry.kind)) errors.push({path: 'ride.line', reason: `"${k}" hauls this kind: what a line hauls has none of its own`});
  return errors;
}

/** Points and slots lie in the thing's own frame, within the margin of its bounds (a stand point within a body's reach). */
function places(entry, points, slots, err) {
  const b = entry.geometry?.bounds_mm;
  const named = [...Object.entries(points).map(([n, v]) => [`points.${n}`, v.at_mm, v.role === 'stand' ? STAND_MARGIN_MM : POINT_MARGIN_MM]),
    ...Object.entries(slots).map(([n, v]) => [`slots.${n}`, v?.at_mm, POINT_MARGIN_MM]),
    ...Object.entries(slots).flatMap(([n, v]) => (Array.isArray(v?.places_mm) ? v.places_mm : []).map((q, k) => [`slots.${n}.places_mm.${k}`, q, POINT_MARGIN_MM]))];
  if (!Array.isArray(b) || b.length !== 3 || !b.every(isInt)) {
    if (Object.values(points).some(v => isObj(v) && v.role !== 'stand') || Object.keys(slots).length) err('geometry.bounds_mm', 'a point or a slot is declared; say the bounds it lies within');
    return;
  }
  const lo = [-(b[0] >> 1), 0, -(b[2] >> 1)], hi = [b[0] >> 1, b[1], b[2] >> 1];
  for (const [path, at, margin] of named) {
    if (!Array.isArray(at) || at.length !== 3 || !at.every(isInt)) continue;
    const axis = at.findIndex((v, i) => v < lo[i] - margin || v > hi[i] + margin);
    if (axis >= 0) err(path.includes('.places_mm.') ? path : `${path}.at_mm`, `${'xyz'[axis]} = ${at[axis]} mm is more than ${margin} mm outside the thing's bounds (${lo[axis]} to ${hi[axis]} mm on ${'xyz'[axis]}, in its own frame)`);
  }
}

/** #12041: a point a hand plays at is one of a thing the page can tell the player of, and that hand gets there from a place to sit or stand at it. */
function played(entry, points, slots, err) {
  const at = Object.entries(points).filter(([, q]) => isObj(q) && PLAYS.includes(q.plays) && vec3(q.at_mm)); if (!at.length) return;
  if (!isObj(entry.links?.player) || !isObj(entry.state?.music)) err(`points.${at[0][0]}.plays`, 'nobody is seen playing it: the page shows whoever the link "player" names while the state "music" is not "silent", and this kind has not both');
  const from = [...Object.entries(points).filter(([, q]) => isObj(q) && q.role === 'stand').map(([n, q]) => [`stands at points.${n}`, q.at_mm, SHOULDERS_MM.stand]),
    ...Object.entries(slots).filter(([, s]) => isObj(s) && s.admits === 'body' && s.posture === 'sit').map(([n, s]) => [`sits in slots.${n}`, s.at_mm, SHOULDERS_MM.sit])].filter(([, q]) => vec3(q));
  for (const [name, q] of from.length ? at : []) {
    const most = PLAYS_WITHIN_MM + (q.plays === 'beat' ? STICK_MM : 0), [who, off] = from.map(([who, f, up]) => [who, Math.hypot(q.at_mm[0] - f[0], q.at_mm[1] - f[1] - up, q.at_mm[2] - f[2])]).sort((a, b) => a[1] - b[1])[0];
    if (off > most) err(`points.${name}.at_mm`, `out of reach: ${Math.ceil(off)} mm from the shoulders of whoever ${who}, the nearest place to play it from; a hand gets ${most} mm`);
  }
}
const vec3 = q => Array.isArray(q) && q.length === 3 && q.every(isInt);

/** Does this slot of the entry admit a thing of this kind? A slot that names no kinds admits any thing; a body's slot none. */
export function admits(entry, slotName, kind) {
  const s = entry?.slots?.[slotName];
  if (!isObj(s)) return {ok: false, reason: `no slot "${slotName}"`};
  if (s.admits !== 'thing') return {ok: false, reason: `slot "${slotName}" admits a body, not a thing`};
  if (s.kinds && !s.kinds.includes(kind)) return {ok: false, reason: `slot "${slotName}" admits ${s.kinds.join(', ')}; ${kind} is not one of them`};
  return {ok: true};
}

/** The rows of an entry: for each row, its slots in order and its two ends (null while a row has a single place). */
export function rowsOf(entry) {
  const out = {};
  for (const [name, s] of Object.entries(entry?.slots ?? {})) if (isObj(s) && typeof s.row === 'string') (out[s.row] ??= []).push([s.place, name]);
  return Object.fromEntries(Object.entries(out).map(([row, l]) => { const slots = l.sort((a, b) => a[0] - b[0]).map(x => x[1]); return [row, {slots, first: slots[0], last: slots.length > 1 ? slots.at(-1) : null}]; }));
}

/** A list: one field, a declared bound, records of small values. Changed by setting the whole list again. */
function listField(f, path, err) {
  only(f, ['n', 'type', 'default', 'audience', 'of', 'most', 'key'], path, err);
  if (!(isInt(f.most) && f.most > 0 && f.most <= LIST_MOST)) err(`${path}.most`, `the most items it ever holds, a whole number from 1 to ${LIST_MOST}`);
  if (!Array.isArray(f.default) || f.default.length) err(`${path}.default`, 'an empty list');
  const of = f.of;
  if (!isObj(of) || !Object.keys(of).length || Object.keys(of).length > RECORD_FIELDS_MOST) { err(`${path}.of`, `a record: one to ${RECORD_FIELDS_MOST} named small fields`); return; }
  for (const [name, r] of Object.entries(of)) {
    const p = `${path}.of.${name}`;
    if (!IDENT.test(name)) { err(p, 'a name is lower_snake_case'); continue; }
    if (!isObj(r)) { err(p, 'a record field is an object'); continue; }
    only(r, ['type', 'values', 'unit'], p, err);
    if (ID_TYPES.has(r.type)) err(`${p}.type`, `"${r.type}" would put an id inside a record; a Soul or a thing is a child node with a link, not a list item`);
    else if (!RECORD_TYPES.includes(r.type)) err(`${p}.type`, `must be one of ${RECORD_TYPES.join(', ')} (a record holds small values only)`);
    else {
      if (r.type === 'enum' && !(Array.isArray(r.values) && r.values.length >= 2 && r.values.every(x => typeof x === 'string' && IDENT.test(x)))) err(`${p}.values`, 'two or more lower_snake_case values');
      if (r.type === 'int' && !UNITS.includes(r.unit)) err(`${p}.unit`, `a whole-number unit (${UNITS.join(', ')})`);
      if (r.type !== 'enum' && r.values !== undefined) err(`${p}.values`, 'only an enum has values');
      if (r.type !== 'int' && r.unit !== undefined) err(`${p}.unit`, 'only an int has a unit');
    }
  }
  if (f.key !== undefined && !(typeof f.key === 'string' && f.key in of)) err(`${path}.key`, 'names a field of the record; items are added, removed and set by it');
}

/** A list's whole value in a form's `set` (#7333): at most its `most` records, each with every field of its `of` and no
 *  other, each a value of that field's type, and no two with the same `key`. */
function listValue(f, v, path, err) {
  const of = isObj(f.of) ? f.of : {};
  if (isInt(f.most) && v.length > f.most) err(path, `${v.length} records; the list holds at most ${f.most}`);
  const keys = new Set();
  v.forEach((r, i) => {
    const p = `${path}.${i}`;
    if (!isObj(r)) { err(p, 'a record: an object of the list\'s fields'); return; }
    for (const k of Object.keys(r)) if (!(k in of)) err(`${p}.${k}`, 'not a field of the list\'s records');
    for (const [k, d] of Object.entries(of)) {
      const x = r[k];
      const ok = d?.type === 'bool' ? typeof x === 'boolean' : d?.type === 'enum' ? d.values?.includes(x) : isInt(x) && (d?.type !== 'duration' || x >= 0);
      if (!ok) err(`${p}.${k}`, `a value of the record's field "${k}" (${d?.type})`);
    }
    if (typeof f.key === 'string' && f.key in r) {
      if (keys.has(r[f.key])) err(`${p}.${f.key}`, `the key "${f.key}" again; each record's is its own`);
      keys.add(r[f.key]);
    }
  });
}

/** A schedule field: a declared bound and a default list of entries (the hours a copy starts with). Set whole by its owner. */
function scheduleField(f, path, err) {
  only(f, ['n', 'type', 'default', 'audience', 'most'], path, err);
  if (!(isInt(f.most) && f.most > 0 && f.most <= LIST_MOST)) err(`${path}.most`, `the most entries it ever holds, a whole number from 1 to ${LIST_MOST}`);
  if (!Array.isArray(f.default)) { err(`${path}.default`, 'a list of entries (empty if none)'); return; }
  if (isInt(f.most) && f.default.length > f.most) err(`${path}.default`, `${f.default.length} entries; the most is ${f.most}`);
  f.default.forEach((e, i) => scheduleEntry(e, `${path}.default.${i}`, err));
}

function scheduleEntry(e, path, err) {
  if (!isObj(e)) { err(path, 'an entry is an object'); return; }
  if (!SCHEDULE_REPEATS.includes(e.repeat)) { err(`${path}.repeat`, `must be one of ${SCHEDULE_REPEATS.join(', ')}`); return; }
  const weekly = e.repeat === 'weekly';
  only(e, weekly ? ['repeat', 'days', 'from_us', 'to_us'] : ['repeat', 'from_us', 'to_us'], path, err);
  const top = weekly ? DAY_US : Number.MAX_SAFE_INTEGER;
  if (!(isInt(e.from_us) && e.from_us >= 0 && e.from_us < top)) err(`${path}.from_us`, weekly ? 'local time of day in whole microseconds, from 0 up to a day' : 'a world time in whole microseconds');
  else if (!(isInt(e.to_us) && e.to_us > e.from_us && e.to_us <= top)) err(`${path}.to_us`, weekly ? 'local time of day in whole microseconds, after from_us and at most a day (an evening that runs past midnight is two entries)' : 'a world time in whole microseconds, after from_us');
  if (weekly && !(Array.isArray(e.days) && e.days.length > 0 && e.days.every(d => WEEKDAYS.includes(d)) && new Set(e.days).size === e.days.length)) err(`${path}.days`, `one to seven different days of ${WEEKDAYS.join(', ')}`);
}

/** What a kind's state costs at its declared bounds: whole values counted with every list at its maximum. The check
 *  gate measures a kind here, never at the empty default (SA-F6a, #2846). */
export function stateAtMax(entry) {
  let values = 0, listValues = 0;
  for (const f of Object.values(entry.state ?? {})) {
    if (f.type === 'list') { const n = f.most * Object.keys(f.of ?? {}).length; values += n; listValues += n; }
    else if (f.type === 'schedule') { values += f.most * 3; listValues += f.most * 3; }
    else values += 1;
  }
  return {values, listValues, children: Object.values(entry.children ?? {}).reduce((a, c) => a + c.most, 0)};
}

function vec(v, path, err, positive = false) {
  if (!Array.isArray(v) || v.length !== 3 || !v.every(x => isInt(x) && (!positive || x > 0))) err(path, `three whole numbers of millimetres${positive ? ' above zero' : ''}`);
}

/** `min` / `max`: whole bounds of an `int` field (or a timed value); an amount moved never takes it past them (SA-F2b). */
function bounds(f, path, err) {
  for (const k of ['min', 'max']) {
    if (f[k] === undefined) continue;
    if (f.type !== 'int' && f.type !== 'timed') err(`${path}.${k}`, 'only an int or a timed value has bounds');
    else if (!isInt(f[k])) err(`${path}.${k}`, 'a whole number in the field\'s unit');
  }
  if (isInt(f.min) && isInt(f.max) && f.min > f.max) err(`${path}.min`, `min ${f.min} is above max ${f.max}`);
}

/** An activity's roles (SA-G1a): each role is one of the kind's link types to a body or a Soul, with how much it is needed
 *  and where its members may be: the activity's own body slots (`this`), or body slots near it (`here`, within_mm; with
 *  `slots`, 0.135 G3, the activity's own slots its members are walked to when it starts; with `shape`, #6481, a shape
 *  sized by how many hold it). */
function roles(entry, err) {
  const table = section(entry, 'roles', err), links = isObj(entry.links) ? entry.links : {}, slots = isObj(entry.slots) ? entry.slots : {};
  const isAcross = (n) => n === 'across' && !isObj(table[n]);
  const named = Object.keys(table).filter(n => n !== 'now' && n !== 'lasts_s' && !isAcross(n));
  if (named.length > ROLES_MOST) err('roles', `kind.too-many: ${named.length} roles; an activity has at most ${ROLES_MOST}`);
  for (const n of named) if (n.length > ROLE_NAME_MOST) err(`roles.${n.slice(0, ROLE_NAME_MOST)}…`, `a role's name is a short plain word, ${ROLE_NAME_MOST} letters at most`);
  for (const [name, r] of Object.entries(table)) {
    if (name === 'now') continue; // the activity's now line, a member of this section (below), never a role
    if (isAcross(name)) { // #11932: two of its members need the ground between them free; a role may have the name
      if (r !== true) err('roles.across', 'true, or left out');
      continue;
    }
    if (name === 'lasts_s') { // #6481: how long a proposal of this activity lasts, s (else 60; 180 with a shape), never a role
      if (!(isInt(r) && r > 0)) err('roles.lasts_s', 'how long a proposal lasts: a whole number of seconds above zero');
      continue;
    }
    const p = `roles.${name}`;
    if (!(isObj(links[name]) && (links[name].from === 'body' || links[name].from === 'soul'))) err(p, 'a role is a link type of this kind whose from end is a body or a Soul');
    if (!isObj(r)) { err(p, 'a role is an object: {"need", "places"}'); continue; }
    only(r, ['need', 'least', 'turns', 'crew', 'places', 'move', 'moves', 'round', 'on_beat', 'follows', 'open', 'part', 'turn', 'leads', 'handed'], p, err);
    // #6373: how many members the role needs before the activity starts (absent: none when optional, else one), and
    // `turns: false` when its members are never turned to face the others (hands on a load).
    if (r.least !== undefined && !(isInt(r.least) && r.least >= 0)) err(`${p}.least`, 'a whole number, zero or more, or left out');
    else if (isInt(r.least) && r.least > (isInt(links[name]?.most) ? links[name].most : 1)) err(`${p}.least`, 'at most the role\'s places (its link\'s most)');
    if (r.turns !== undefined && r.turns !== false) err(`${p}.turns`, 'false, or left out');
    // #5434: `crew: false` when its members are apart from the activity's crew: one who takes a load from another
    // level is never its front, back or side and is not counted in its size.
    if (r.crew !== undefined && r.crew !== false) err(`${p}.crew`, 'false, or left out');
    // #6592: a plain join may take this role (left out: only when the role is optional).
    if (r.open !== undefined && typeof r.open !== 'boolean') err(`${p}.open`, 'true or false, or left out');
    rolePart(entry, r.part, `${p}.part`, err, r.places);
    // souls#7921: when it is this role's turn, a state field and its value (a part's `while` shape), or an enum field
    // one of whose values is the role's name; a member's client reads it from the copy and wakes the role's holder.
    if (r.turn !== undefined) fieldIs(entry, r.turn, `${p}.turn`, err, name);
    // souls#7922: the other roles this one leads (a deck's player leads the dancers), the roles whose part or play waits
    // on its holder; a member's client names the lead role with its join when nobody holds it.
    if (r.leads !== undefined) {
      if (!Array.isArray(r.leads) || !r.leads.length) err(`${p}.leads`, 'a list of this kind\'s other roles, never empty');
      else r.leads.forEach((n, i) => {
        if (typeof n !== 'string' || n === name || n === 'now' || n === 'lasts_s' || isAcross(n) || !(n in table) || r.leads.indexOf(n) < i) err(`${p}.leads.${i}`, 'names another role of this kind, once');
      });
    }
    // #10932: what an act's step may offer whoever holds this role, and whose; without it nothing is ever offered here.
    if (r.handed !== undefined) {
      const h = r.handed, hp = `${p}.handed`;
      if (!isObj(h) || Object.keys(h).length !== 2 || !('kinds' in h && 'by' in h)) err(hp, 'an object: {"kinds", "by"}');
      else if (!(Array.isArray(h.kinds) && h.kinds.length)) err(`${hp}.kinds`, 'a list of kinds, never empty');
      else {
        const odd = h.kinds.findIndex((k) => !(typeof k === 'string' && k.includes(':')));
        if (odd >= 0) err(`${hp}.kinds.${odd}`, 'a kind, "namespace:name"');
        else if (!(typeof h.by === 'string' && Object.hasOwn(links, h.by) && links[h.by]?.from === 'body')) err(`${hp}.by`, 'names a role or a link of this kind, from a body');
      }
    }
    // 0.135 G2: the role whose member follows the other's.
    if (r.follows !== undefined && r.follows !== true) err(`${p}.follows`, 'true, or left out');
    // 0.134 T3: the move begins on the world's beat, and again on the next after it ends, until the member leaves.
    if (r.on_beat !== undefined && r.on_beat !== true) err(`${p}.on_beat`, 'true, or left out');
    if (!ROLE_NEEDS.includes(r.need)) err(`${p}.need`, `one of ${ROLE_NEEDS.join(', ')}`);
    // 0.134 T1: the move (content/moves) a member of this role aims at the other member when the activity starts.
    if (r.move !== undefined && !(typeof r.move === 'string' && (/^[a-z][a-z0-9_]*$/.test(r.move) || FULL.test(r.move)))) err(`${p}.move`, 'a movement by its name, or one of another kind by its full name');
    const pl = r.places, pp = `${p}.places`;
    if (!isObj(pl)) { err(pp, 'an object: {"in", ...}'); continue; }
    if (!PLACES_IN.includes(pl.in)) { err(`${pp}.in`, `one of ${PLACES_IN.join(', ')}`); continue; }
    if (pl.in === 'this') {
      only(pl, ['in', 'slots', 'posture'], pp, err);
      if (!(Array.isArray(pl.slots) && pl.slots.length)) err(`${pp}.slots`, 'a list of this kind\'s own slots, never empty');
      else pl.slots.forEach((n, i) => { if (slots[n]?.admits !== 'body') err(`${pp}.slots.${i}`, 'names a slot of this kind that admits a body'); });
    } else {
      only(pl, ['in', 'within_mm', 'posture', 'slots', ...SHAPE_KEYS], pp, err);
      if (!(isInt(pl.within_mm) && pl.within_mm > 0)) err(`${pp}.within_mm`, 'how near the activity, whole millimetres above zero');
      if (pl.slots !== undefined && !(Array.isArray(pl.slots) && pl.slots.length && pl.slots.every((n) => slots[n]?.admits === 'body'))) err(`${pp}.slots`, 'a list of this kind\'s own slots that admit a body, or left out');
      roleShape(pl, pp, err);
    }
    if (pl.posture !== undefined && !POSTURES.includes(pl.posture)) err(`${pp}.posture`, `one of ${POSTURES.join(', ')}`);
  }
}

/** #6481: a role standing on open ground in a shape sized by its members' count, in place of a list of slots: `shape`
 *  (ring, rows, line or pairs), `apart_mm` (how far apart its places are), `row_mm` (rows, and the two of a pair: #6491) and `facing` (front, centre, or partner for
 *  pairs; left out, a ring faces its middle and pairs each other). The engine works the places out
 *  (`replica::arrange::around`). A role with no slots and no shape in such an activity stands in it too. */
export const ROLE_SHAPES = Object.freeze(['ring', 'rows', 'line', 'pairs']);
const SHAPE_KEYS = ['shape', 'apart_mm', 'row_mm', 'facing'];
function roleShape(pl, pp, err) {
  if (pl.shape === undefined) {
    for (const k of ['apart_mm', 'row_mm', 'facing']) if (pl[k] !== undefined) err(`${pp}.${k}`, 'a shape\'s, with "shape"');
    return;
  }
  if (!ROLE_SHAPES.includes(pl.shape)) err(`${pp}.shape`, `one of ${ROLE_SHAPES.join(', ')}`);
  if (pl.slots !== undefined) err(`${pp}.slots`, 'a shape or a list of slots, not both');
  if (pl.posture !== undefined) err(`${pp}.posture`, 'a shape stands its members: no posture');
  if (pl.apart_mm !== undefined && !(isInt(pl.apart_mm) && pl.apart_mm > 0)) err(`${pp}.apart_mm`, 'how far apart its places are, whole millimetres above zero');
  if (pl.row_mm !== undefined && !(isInt(pl.row_mm) && pl.row_mm > 0)) err(`${pp}.row_mm`, 'how far apart its rows, or the two of a pair, are, whole millimetres above zero');
  if (pl.facing !== undefined && !(['front', 'centre'].includes(pl.facing) || (pl.facing === 'partner' && pl.shape === 'pairs'))) err(`${pp}.facing`, 'front, centre, or partner for pairs');
}

/** #6592: a role's part, what a member does while it holds the role: an act of the body's own kind (check.mjs looks it
 *  up), while a state field of this entry has a value, on the world's beat. */
function rolePart(entry, part, p, err, places) {
  if (part === undefined) return;
  if (!isObj(part)) { err(p, 'an object: {"act", "while", "on_beat", "on", "hands_at"}'); return; }
  only(part, ['act', 'while', 'on_beat', 'on', 'hands_at'], p, err);
  // #8301: `on: "this"`, the act is a form of this kind, done at the member's own place: `hands_at` names its argument
  // given the point that place's hands work at (the slot's `hands_at`), so a diner eats from its own bowl
  const own = part.on === 'this';
  if (part.on !== undefined && !own) err(`${p}.on`, '"this" (a form of this kind), or left out (a form of the body\'s own kind)');
  if (!(typeof part.act === 'string' && /^[a-z][a-z0-9_]*$/.test(part.act))) err(`${p}.act`, own ? 'a form of this kind, by name' : 'a form of the body\'s own kind, by name');
  else if (own && !isObj(entry.forms?.[part.act])) err(`${p}.act`, 'a form of this kind, by name');
  if (part.hands_at !== undefined) {
    const slots = isObj(entry.slots) ? entry.slots : {}, own_places = places?.in === 'this' && Array.isArray(places.slots) ? places.slots : [];
    const takes = own ? entry.forms?.[part.act]?.takes?.[part.hands_at] : undefined;
    if (!own || takes?.type !== 'part') err(`${p}.hands_at`, 'with "on": "this" only: the act\'s argument of type part given the point its member\'s place works at');
    else if (!own_places.length || own_places.some((sl) => typeof slots[sl]?.hands_at !== 'string')) err(`${p}.hands_at`, 'every place of the role is a slot of this kind that names its "hands_at"');
  }
  if (part.on_beat !== undefined && part.on_beat !== true) err(`${p}.on_beat`, 'true, or left out');
  if (part.while !== undefined) fieldIs(entry, part.while, `${p}.while`, err);
}

/** A state field of this entry and one of its values, `{field, is}`: a role part's `while`, and (souls#7921) a role's
 *  `turn`, where `is` may be left out (`own`, the role's name) for an enum field one of whose values is that name. */
function fieldIs(entry, w, p, err, own = null) {
  if (!isObj(w)) { err(p, 'an object: {"field", "is"}'); return; }
  only(w, ['field', 'is'], p, err);
  const fd = isObj(entry.state) ? entry.state[w.field] : undefined;
  if (!(typeof w.field === 'string' && isObj(fd))) { err(`${p}.field`, 'names a state field of this kind'); return; }
  const v = w.is;
  if (v === undefined && own !== null) {
    if (!(fd.type === 'enum' && fd.values?.includes(own))) err(`${p}.is`, `a value of field "${w.field}", or left out for an enum field one of whose values is "${own}"`);
    return;
  }
  const ok = fd.type === 'bool' ? typeof v === 'boolean' : fd.type === 'enum' ? fd.values?.includes(v) : fd.type === 'int' ? isInt(v) : false;
  if (!ok) err(`${p}.is`, `a value of field "${w.field}" (${fd.type}; a bool, enum or int field)`);
}

/** An activity's "now" line (SA-G1b, #2873), `roles.now`: a member of the activity's own section (17), so `now` is never a
 *  role's name. The role or link whose ends have the floor (a link that is no role: a panel's floor, one speaker at a time,
 *  #6092), or the holder of a linked thing (`{"held": "<link>"}`, a microphone's, #8648), the enum field that is its stage, and the timed field counting down to its end. Each part is optional; no other
 *  key. */
function nowLine(entry, err) {
  const n = isObj(entry.roles) ? entry.roles.now : undefined;
  if (n === undefined) return;
  if (!isObj(n)) { err('roles.now', 'an object: {"floor", "stage", "ends"}'); return; }
  const state = isObj(entry.state) ? entry.state : {};
  only(n, ['floor', 'stage', 'ends'], 'roles.now', err);
  const links = isObj(entry.links) ? entry.links : {};
  // #8648: or whoever holds the thing at the end of a link: `{"held": "<link>"}`
  const held = isObj(n.floor) && Object.keys(n.floor).length === 1 && typeof n.floor.held === 'string' && isObj(links[n.floor.held]) ? links[n.floor.held] : undefined;
  const named = typeof n.floor === 'string' && n.floor !== 'now' && (n.floor in entry.roles || isObj(links[n.floor]));
  if (n.floor !== undefined && !named && !(held?.from === 'thing' && held.most === 1)) err('roles.now.floor', 'names a role or a link of this kind, or is {"held": "<link>"}, a link of most 1 from a thing: whoever holds that thing has the floor');
  if (n.stage !== undefined && state[n.stage]?.type !== 'enum') err('roles.now.stage', 'names an enum field of this kind');
  if (n.ends !== undefined && state[n.ends]?.type !== 'timed') err('roles.now.ends', 'names a timed field of this kind, counting down');
}

function field(f, path, links, err, taken = false) {
  if (!isObj(f)) { err(path, 'a field is an object'); return; }
  if (f.type !== 'list' && f.type !== 'schedule') only(f, ['n', 'type', 'default', 'audience', 'values', 'unit', 'min', 'max', 'ends'], path, err);
  // #7911: `ends` names the link that says this thing's place (else it is where it stands): what is held there ends
  // when the world's time reaches this field.
  if (f.ends !== undefined && !(f.type === 'duration' && typeof f.ends === 'string' && isObj(links?.[f.ends]))) err(`${path}.ends`, 'a duration field\'s ends names a link of this kind: the one that says its place');
  bounds(f, path, err);
  if (taken) { if (f.audience !== undefined) err(`${path}.audience`, 'this field takes the container\'s audience (closed); it declares none of its own'); }
  else audience(f, path, links, err);
  if (ID_TYPES.has(f.type)) { err(`${path}.type`, `"${f.type}" would put an id inside a field; a relation is a link (links section)`); return; }
  if (!FIELD_TYPES.includes(f.type)) { err(`${path}.type`, `must be one of ${FIELD_TYPES.join(', ')}`); return; }
  if (f.type === 'list') { listField(f, path, err); return; }
  if (f.type === 'schedule') { scheduleField(f, path, err); return; }
  if (!('default' in f)) err(`${path}.default`, 'every field has a default');
  const d = f.default;
  if (f.type === 'bool' && typeof d !== 'boolean') err(`${path}.default`, 'true or false');
  if (f.type === 'enum') {
    if (!Array.isArray(f.values) || f.values.length < 2 || !f.values.every(x => typeof x === 'string' && IDENT.test(x))) err(`${path}.values`, 'two or more lower_snake_case values');
    else if (!f.values.includes(d)) err(`${path}.default`, 'one of its values');
  }
  if (f.type === 'int') {
    const rate = typeof f.unit === 'string' && f.unit.endsWith('/s') ? f.unit.slice(0, -2) : f.unit;
    if (!UNITS.includes(rate)) err(`${path}.unit`, `a whole-number unit (${UNITS.join(', ')}), or a rate per second written <unit>/s`);
    if (!isInt(d)) err(`${path}.default`, 'a whole number');
  }
  if (f.type === 'timed') {
    if (!UNITS.includes(f.unit) && f.unit !== 'us') err(`${path}.unit`, `a whole-number unit (${UNITS.join(', ')}, or us for a countdown); the rate is in that unit per second`);
    if (!isObj(d)) err(`${path}.default`, `an object: {${TIMED_KEYS.join(', ')}}`);
    else {
      only(d, TIMED_KEYS, `${path}.default`, err);
      for (const k of TIMED_KEYS) if (!isInt(d[k]) || (k === 'set_us' && d[k] < 0)) err(`${path}.default.${k}`, k === 'set_us' ? 'the world time it was set, whole microseconds' : 'a whole number');
    }
  }
  if (f.type === 'duration' && !(isInt(d) && d >= 0)) err(`${path}.default`, 'whole microseconds');
  if (f.type === 'text' && d !== null) err(`${path}.default`, 'null; inline words in state are refused, a text field holds a reference once written');
  if (f.type !== 'enum' && f.values !== undefined) err(`${path}.values`, 'only an enum has values');
  if (f.type !== 'int' && f.type !== 'timed' && f.unit !== undefined) err(`${path}.unit`, 'only an int or a timed value has a unit');
}

const isArg = v => isObj(v) && Object.keys(v).length === 1 && typeof v.arg === 'string';

function form(f, path, ctx, err) {
  if (!isObj(f)) { err(path, 'a form is an object'); return; }
  only(f, ['who', 'starts', 'takes', 'needs', 'steps', 'effects', 'hatch', 'ends', 'either_way'], path, err);
  // #11808: a way with two ends (a bridge) is walked from the end its walker comes to, out at the other.
  if (f.either_way !== undefined) {
    const ends = Array.isArray(f.steps) ? f.steps : [], walk = (s) => isObj(s) && s.step === 'walk_to' && typeof s.point === 'string';
    if (f.either_way !== true) err(`${path}.either_way`, 'true, or left out');
    else if (ends.length !== 2 || !ends.every(walk) || ends[0].point === ends[1].point) err(`${path}.either_way`, 'only an act of two walks, to one end of the thing and to the other');
  }
  if (f.hatch !== undefined) hatch(f, path, ctx, err);
  // #6929: `ends` says this form ends the thing's activity: the world tells every holder of a role why (these words, by
  // key) and that its next command is its leave. Only an entry whose roles are its links has members to tell.
  if (f.ends !== undefined) {
    if (!(typeof f.ends === 'string' && f.ends in ctx.text)) err(`${path}.ends`, 'names an entry of the text table: why the activity is over');
    const roles = Object.keys(ctx.roles).filter((r) => r !== 'now' && r in ctx.links);
    if (!roles.length) err(`${path}.ends`, 'only a kind whose roles are its links has members to tell its activity is over');
  }
  const placed = v => typeof v === 'string' && (v in ctx.points || v in ctx.slots || isObj(ctx.areas[v]) && 'at_mm' in ctx.areas[v]);
  const takes = isObj(f.takes) ? f.takes : {};
  if (f.takes !== undefined && !isObj(f.takes)) err(`${path}.takes`, 'a table of argument name to type');
  for (const [name, a] of Object.entries(takes)) {
    const p = `${path}.takes.${name}`;
    if (!IDENT.test(name) || !isObj(a)) { err(p, 'an argument is a lower_snake_case name and an object'); continue; }
    only(a, CHOICE_TYPES.includes(a.type) ? ['type', 'of', 'default'] : ['slot', 'part'].includes(a.type) ? ['type', 'select', 'of'] : NUMBER_TYPES.includes(a.type) || a.type === 'thing' ? ['type', 'select', 'default'] : ['type', 'select'], p, err);
    if (!ARG_TYPES.includes(a.type)) err(`${p}.type`, `must be one of ${ARG_TYPES.join(', ')}`);
    if (a.select !== undefined) select(a.select, `${p}.select`, err);
    // #10154: the value the argument has when the act leaves it out, of its own type: only a Soul's act leaves one out.
    if (a.default !== undefined && (CHOICE_TYPES.includes(a.type) || NUMBER_TYPES.includes(a.type))) {
      if (NUMBER_TYPES.includes(a.type)) { if (!(Number.isSafeInteger(a.default) && a.default >= 0)) err(`${p}.default`, `the ${a.type} it is when the act leaves it out: a whole number, zero or more`); }
      else if (!(Array.isArray(a.of) && a.of.includes(a.default))) err(`${p}.default`, 'the choice it is when the act leaves it out: one of its "of"');
      if (a.select !== undefined) err(`${p}.default`, 'an argument is chosen by its "select" or states its value, not both');
      if (f.starts !== 'act') err(`${p}.default`, 'only a form a Soul starts (starts: act) has arguments to leave out');
    }
    // #11272: a thing left out may be who acts. Its `select` stays beside it, for a world from before that reads no `me`.
    if (a.default !== undefined && a.type === 'thing') {
      if (a.default !== 'me') err(`${p}.default`, 'the thing it is when the act leaves it out: only "me", the body of who acts; any other is chosen by its "select"');
      if (f.starts !== 'act') err(`${p}.default`, 'only a form a Soul starts (starts: act) has arguments to leave out');
    }
    // #7036: a slot argument may list its choices, slots of this thing (a role's own places): any other is refused
    // (`not_a_choice`), and one left out is chosen among them.
    if (a.type === 'slot' && a.of !== undefined) {
      if (!(Array.isArray(a.of) && a.of.length >= 1 && a.of.every(x => typeof x === 'string' && x in ctx.slots) && new Set(a.of).size === a.of.length)) err(`${p}.of`, 'the choices, one or more different slots of this kind');
      if (isObj(a.select) && a.select.in !== undefined && a.select.in !== 'this') err(`${p}.of`, 'choices are slots of this thing; a seat of another thing is the world\'s to choose');
    }
    // A part argument may list its choices too: places of this thing where its steps go (a meal's bowls).
    if (a.type === 'part' && a.of !== undefined && !(Array.isArray(a.of) && a.of.length >= 1 && a.of.every(placed) && new Set(a.of).size === a.of.length)) err(`${p}.of`, 'the choices, one or more different points, slots or placed areas of this kind');
    if (CHOICE_TYPES.includes(a.type)) {
      // A choice is from a closed list the form declares: two or more different names, each a field of this kind (or a value).
      if (!(Array.isArray(a.of) && a.of.length >= 2 && a.of.every(x => typeof x === 'string' && IDENT.test(x)) && new Set(a.of).size === a.of.length)) err(`${p}.of`, `the choices, two or more different lower_snake_case ${a.type === 'field' ? 'state field names of this kind' : 'values'}`);
      else if (a.type === 'field') {
        a.of.forEach((x, i) => { if (!(x in ctx.state)) err(`${p}.of.${i}`, `"${x}" is not a state field of this kind`); });
        const types = new Set(a.of.map(x => ctx.state[x]?.type));
        if (types.size > 1) err(`${p}.of`, 'fields of one type, so one value or need fits every choice');
        if (a.of.some(x => ['list', 'schedule', 'timed', 'text'].includes(ctx.state[x]?.type))) err(`${p}.of`, 'a choice of bool, enum, int or duration fields: a list, a schedule, a timed value or a text is set its own way');
      }
    }
  }
  // The names a field reference stands for: the field itself, or every choice of a `field` argument.
  const fieldsOf = v => isArg(v) ? (takes[v.arg]?.type === 'field' && Array.isArray(takes[v.arg].of) ? takes[v.arg].of : []) : [v];
  const arg = (v, p, types) => {
    if (!(v.arg in takes)) err(p, `argument "${v.arg}" is not in takes`);
    else if (types && !types.includes(takes[v.arg].type)) err(p, `argument "${v.arg}" must be of type ${types.join(' or ')}`);
  };
  const place = (v, p) => {
    // A field argument used as a place: each choice also names a point, slot or placed area (a shoot and its tip).
    if (isArg(v) && takes[v.arg]?.type === 'field') { fieldsOf(v).forEach(x => { if (!placed(x)) err(p, `choice "${x}" of argument "${v.arg}" names no point, slot or placed area of this kind`); }); }
    else if (isArg(v)) arg(v, p, ['slot', 'part', 'thing']);
    else if (!placed(v)) err(p, 'names a point, slot or placed area of this kind, or an argument');
  };
  const slot = (v, p) => { if (isArg(v)) arg(v, p, ['slot']); else if (!(v in ctx.slots)) err(p, 'names a slot of this kind, or an argument'); };
  const thingArg = (v, p) => { if (!isArg(v)) err(p, 'an argument of type thing'); else arg(v, p, ['thing']); };
  const subject = (v, p) => { if (isArg(v)) arg(v, p, ['thing']); else if (!SUBJECTS.includes(v)) err(p, `one of ${SUBJECTS.join(', ')}, or a thing argument`); };
  const fieldName = (v, p, choice = false) => {
    if (choice && isArg(v)) arg(v, p, ['field']);
    else if (!(typeof v === 'string' && v in ctx.state)) err(p, choice ? 'names a state field of this kind, or a field argument' : 'names a state field of this kind');
  };
  const linkName = (v, p) => { if (!(typeof v === 'string' && v in ctx.links)) err(p, 'names a link type of this kind'); };
  const value = (fname, v, p, whole = false) => {
    if (isArg(fname)) { for (const x of fieldsOf(fname)) value(x, v, p, whole); return; }
    const fd = ctx.state[fname];
    if (fd?.type === 'schedule') { err(p, 'a schedule is set whole by its owner and read by clients; a form does not write one'); return; }
    if (isArg(v) && takes[v.arg]?.type === 'value') {
      // every choice of a value argument is a value of the field (of every field a field argument may name)
      if (Array.isArray(takes[v.arg].of)) for (const x of takes[v.arg].of) value(fname, x, p);
      return;
    }
    if (isArg(v)) {
      arg(v, p);
      if (takes[v.arg]?.type === 'field') { err(p, `argument "${v.arg}" names a field; a value comes from a value argument`); return; }
      const at = takes[v.arg]?.type;
      // Words are kept by reference (contract T8, #2662): only a text argument reaches a text field, and nothing else does.
      if (fd && at && (fd.type === 'text') !== (at === 'text')) err(p, fd.type === 'text' ? `argument "${v.arg}" is ${at}; a text field is set from a text argument (a reference)` : `argument "${v.arg}" is text; field "${fname}" is ${fd.type}, and a text argument goes only to a text field`);
      return;
    }
    if (!fd) return;
    // #7333: a set writes a list whole, from a literal list of its records (a board set out, a rack's shelves cleared).
    if (fd.type === 'list' && whole && Array.isArray(v)) { listValue(fd, v, p, err); return; }
    if (fd.type === 'text' && v !== null) { err(p, 'inline words in state; a text field holds a reference, so set it from a text argument (or null to clear it)'); return; }
    const ok = fd.type === 'bool' ? typeof v === 'boolean' : fd.type === 'enum' ? fd.values?.includes(v) : fd.type === 'int' || fd.type === 'duration' ? isInt(v) : v === null;
    if (!ok) err(p, `not a value of field "${fname}" (${fd.type})`);
  };

  if (typeof f.who === 'string') { if (!WHO.includes(f.who)) err(`${path}.who`, `one of ${WHO.join(', ')}, or {"link": <link type>}`); }
  else if (isObj(f.who)) { only(f.who, ['link'], `${path}.who`, err); linkName(f.who.link, `${path}.who.link`); }
  else err(`${path}.who`, 'who may: required');
  if (!STARTS.includes(f.starts)) err(`${path}.starts`, `one of ${STARTS.join(', ')}`);
  if ((f.starts === 'timer') !== (f.who === 'world')) err(`${path}.who`, 'a form started by a timer is the world\'s, and only such a form is');

  list(f.needs, `${path}.needs`, 'need', NEEDS, err, (withWords, p) => {
    // `says`: the words of this need's refusal, a key of the text table (words by reference, SA-F6b).
    const {says, ...n} = withWords;
    if ('says' in withWords && !(typeof says === 'string' && says in ctx.text)) err(`${p}.says`, 'names an entry of the text table: the words of this need\'s refusal');
    if (n.need === 'state' && ('link' in n || 'of' in n)) {
      // A field of another node: the place at the end of a link (`from: "place"`, most 1), or the thing a `thing`
      // argument names (`of`). It is that node's kind's field, numbered and with its audience there, so its name and
      // values are checked when the rules read it.
      only(n, ['need', 'link', 'of', 'field', 'is', 'not', 'at_least', 'at_most'], p, err);
      if ('link' in n && 'of' in n) err(p, 'one of link (the place this thing stands in, or the thing it is tied to) or of (the thing an argument names), not both');
      else if ('link' in n) {
        linkName(n.link, `${p}.link`);
        const l = ctx.links[n.link];
        if (isObj(l) && !((l.from === 'place' || l.from === 'thing') && l.most === 1)) err(`${p}.link`, 'a link to the place this thing stands in, or to the thing it is tied to: from "place" or "thing", most 1');
      } else if (isArg(n.of)) arg(n.of, `${p}.of`, ['thing']);
      else err(`${p}.of`, 'a thing argument: {"arg": <name>}');
      if (!(typeof n.field === 'string' && IDENT.test(n.field))) err(`${p}.field`, `names a state field of the ${!('link' in n) ? 'named thing\'s' : ctx.links[n.link]?.from === 'thing' ? 'tied thing\'s' : 'place\'s'} kind, lower_snake_case`);
      const ranged = 'at_least' in n || 'at_most' in n, exact = 'is' in n, negated = 'not' in n;
      if (ranged) {
        if (exact || negated) err(p, 'a range (at_least, at_most) or one of is, not; not both');
        for (const k of ['at_least', 'at_most']) if (k in n && !isInt(n[k])) err(`${p}.${k}`, 'a whole number');
        if (isInt(n.at_least) && isInt(n.at_most) && n.at_least > n.at_most) err(p, 'at_least is above at_most; nothing is in that range');
      } else if (exact === negated) err(p, 'exactly one of is, not, or a range (at_least, at_most)');
      else { const v = exact ? n.is : n.not; if (!(typeof v === 'boolean' || isInt(v) || (typeof v === 'string' && IDENT.test(v)))) err(`${p}.${exact ? 'is' : 'not'}`, 'a flag, a whole number or an enum value'); }
    } else if (n.need === 'state') {
      only(n, ['need', 'field', 'is', 'not', 'at_least', 'at_most'], p, err);
      fieldName(n.field, `${p}.field`, true);
      const ranged = 'at_least' in n || 'at_most' in n, exact = 'is' in n, negated = 'not' in n;
      if (ranged) {
        if (exact || negated) err(p, 'a range (at_least, at_most) or one of is, not; not both');
        for (const x of fieldsOf(n.field)) { const fd = ctx.state[x]; if (fd && fd.type !== 'int' && fd.type !== 'duration' && fd.type !== 'timed') err(`${p}.field`, 'a range needs an int or duration field, or a timed value'); }
        for (const k of ['at_least', 'at_most']) if (k in n && !isInt(n[k])) err(`${p}.${k}`, 'a whole number');
        if (isInt(n.at_least) && isInt(n.at_most) && n.at_least > n.at_most) err(p, 'at_least is above at_most; nothing is in that range');
      } else if (exact === negated) err(p, 'exactly one of is, not, or a range (at_least, at_most)');
      else value(n.field, exact ? n.is : n.not, `${p}.${exact ? 'is' : 'not'}`);
    } else if (n.need === 'slot_free') { only(n, ['need', 'slot'], p, err); slot(n.slot, `${p}.slot`); }
    else if (n.need === 'within_reach') { only(n, ['need', 'point'], p, err); place(n.point, `${p}.point`); }
    else if (n.need === 'held_by_actor') { only(n, ['need', 'thing'], p, err); if (n.thing !== undefined) thingArg(n.thing, `${p}.thing`); }
    else if (n.need === 'not_in_hand') only(n, ['need'], p, err);
    else if (n.need === 'linked' || n.need === 'unlinked') {
      // `end: "actor"`: the actor is (not) at the other end of this link on this thing (only its author takes it down).
      only(n, ['need', 'link', 'end', 'side'], p, err);
      linkName(n.link, `${p}.link`);
      if ('end' in n && n.end !== 'actor') err(`${p}.end`, 'actor: whether the actor is one of the link\'s ends; leave it out for whether the link has any end');
      // `side` (#9211): of the ties between things, only those this thing made (`own`), or only those others made to it.
      if ('side' in n) {
        if (!SIDES.includes(n.side)) err(`${p}.side`, `one of ${SIDES.join(', ')}: the ties this thing made, or those other things made to it; leave it out for both`);
        if ('end' in n) err(`${p}.side`, 'one of end (is the actor linked) or side (which thing made the tie), not both');
        if (isObj(ctx.links[n.link]) && ctx.links[n.link].from !== 'thing') err(`${p}.side`, `kind.side-not-a-tie: link "${n.link}" is from ${ctx.links[n.link].from}; only a link from a thing has two sides`);
      }
    } else if (n.need === 'most_per') {
      // The actor is linked by this link to fewer than its most_per things of this kind under this thing's parent.
      only(n, ['need', 'link'], p, err);
      linkName(n.link, `${p}.link`);
      const l = ctx.links[n.link];
      if (isObj(l) && !(isInt(l.most_per) && l.per === 'parent')) err(`${p}.link`, 'a link with most_per counted per parent ("per": "parent"); a world-wide most_per is not read from one thing');
    } else if (n.need === 'moves') {
      only(n, ['need', 'thing', 'by'], p, err);
      thingArg(n.thing, `${p}.thing`);
      if (!MOVED_BY.includes(n.by)) err(`${p}.by`, `how the form moves it, one of ${MOVED_BY.join(', ')}`);
    }
    else if (n.need === 'hand') {
      only(n, ['need', 'free', 'empty', 'holds', 'holds_none'], p, err);
      const which = ['free', 'empty', 'holds', 'holds_none'].filter(k => k in n);
      if (which.length !== 1) err(p, 'exactly one of free (one hand free), empty (every hand empty), holds, holds_none (no hand holds that kind)');
      else if ('free' in n) { if (n.free !== true) err(`${p}.free`, 'true (a hand that must hold something is "holds")'); }
      else if ('empty' in n) { if (n.empty !== true) err(`${p}.empty`, 'true: every hand holds nothing'); }
      // #8880: no hand holds a thing of that kind, whatever its revision
      else if ('holds_none' in n) { if (!(typeof n.holds_none === 'string' && KIND.test(n.holds_none))) err(`${p}.holds_none`, 'a kind, "namespace:name": no hand may hold one'); }
      else if (!(typeof n.holds === 'string' && KIND.test(n.holds))) err(`${p}.holds`, 'a kind, "namespace:name"');
    } else if (n.need === 'sum') {
      // The sum of int fields of this kind, one unit, `at_least` and/or `at_most` a whole number; with `after_moves`,
      // as this form's transfers would leave them (a capacity shared by several fields).
      only(n, ['need', 'fields', 'at_least', 'at_most', 'after_moves'], p, err);
      const fs = Array.isArray(n.fields) ? n.fields : [];
      if (fs.length < 2 || new Set(fs).size !== fs.length) err(`${p}.fields`, 'two or more different state fields of this kind');
      fs.forEach((x, k) => { if (ctx.state[x]?.type !== 'int') err(`${p}.fields.${k}`, 'names an int state field of this kind'); });
      if (new Set(fs.map(x => ctx.state[x]?.unit)).size > 1) err(`${p}.fields`, 'fields of one unit: only amounts of one unit add up');
      if (!('at_least' in n) && !('at_most' in n)) err(p, 'at_least and/or at_most');
      for (const k of ['at_least', 'at_most']) if (k in n && !isInt(n[k])) err(`${p}.${k}`, 'a whole number');
      if (isInt(n.at_least) && isInt(n.at_most) && n.at_least > n.at_most) err(p, 'at_least is above at_most; nothing is in that range');
      if ('after_moves' in n && n.after_moves !== true) err(`${p}.after_moves`, 'true: the sum as this form\'s transfers leave it; leave it out for the sum now');
      if (n.after_moves === true && !(Array.isArray(f.effects) && f.effects.some(e => e?.change === 'transfer' && (e.from === 'this' || e.into === 'this')))) err(`${p}.after_moves`, 'this form has no transfer into or out of this thing');
    } else if (n.need === 'any') {
      // At least one of two or more fields of this kind is not a value: sand that is not smooth everywhere.
      only(n, ['need', 'fields', 'not'], p, err);
      const fs = Array.isArray(n.fields) ? n.fields : [];
      if (fs.length < 2 || new Set(fs).size !== fs.length) err(`${p}.fields`, 'two or more different state fields of this kind');
      fs.forEach((x, k) => fieldName(x, `${p}.fields.${k}`));
      if (!('not' in n)) err(`${p}.not`, 'the value that at least one of the fields differs from');
      else if (isArg(n.not)) err(`${p}.not`, 'a value written out, not an argument');
      else for (const x of fs) if (x in ctx.state) value(x, n.not, `${p}.not`);
    } else if (n.need === 'room' || n.need === 'enough') {
      only(n, ['need'], p, err);
      if (!(Array.isArray(f.effects) && f.effects.some(e => e?.change === 'transfer'))) err(p, `${n.need} is about every amount the form's transfers move (room where it lands, enough at its source); this form has no transfer`);
    } else { only(n, ['need', 'link'], p, err); linkName(n.link, `${p}.link`); }
  });
  list(f.steps, `${path}.steps`, 'step', STEPS, err, (s, p) => {
    if (s.step === 'walk_to') { only(s, ['step', 'point'], p, err); place(s.point, `${p}.point`); }
    else if (s.step === 'sit') { only(s, ['step', 'slot'], p, err); slot(s.slot, `${p}.slot`); }
    else if (s.step === 'move') {
      only(s, ['step', 'move', 'at', 'toward', 'for_s', 'from'], p, err);
      // #5796: made from where the body is: no walk to its point; out of the move's reach it is refused
      if (s.from !== undefined && s.from !== 'here') err(`${p}.from`, '"here": the move is made from where the body is, or leave it out');
      if (typeof s.move !== 'string' || !(IDENT.test(s.move) || FULL.test(s.move))) err(`${p}.move`, 'names a move (moves are data, SA-D4)');
      // 0.135: the move repeats back to back for whole seconds (1 to 3600), written out or a `count` argument with a default
      const secs = (n) => isInt(n) && n >= 1 && n <= 3600;
      if (s.for_s !== undefined && !secs(s.for_s)) {
        if (!(isObj(s.for_s) && typeof s.for_s.arg === 'string' && (s.for_s.default === undefined || secs(s.for_s.default)))) err(`${p}.for_s`, 'whole seconds from 1 to 3600, or {"arg": <a count it takes>, "default": <seconds>}');
        else { only(s.for_s, ['arg', 'default'], `${p}.for_s`, err); arg(s.for_s, `${p}.for_s`, ['count']); }
      }
      if (s.at !== undefined) place(s.at, `${p}.at`);
      if (s.toward !== undefined && !isArg(s.toward)) err(`${p}.toward`, 'an argument');
      else if (s.toward !== undefined) arg(s.toward, `${p}.toward`, ['thing', 'slot', 'part']);
    } else if (s.step === 'take') { only(s, ['step', 'slot'], p, err); if (s.slot !== undefined) slot(s.slot, `${p}.slot`); }
    else if (s.step === 'put') {
      only(s, ['step', 'slot', 'place'], p, err);
      if (s.slot !== undefined && s.place !== undefined) err(p, 'a slot or a place, not both');
      if (s.slot !== undefined) slot(s.slot, `${p}.slot`);
      if (s.place !== undefined) placement(s.place, `${p}.place`, arg, err);
    }
    else if (s.step === 'settle') { only(s, ['step', 'posture'], p, err); if (!POSTURES.includes(s.posture)) err(`${p}.posture`, `a ground posture taken where the body stands, one of ${POSTURES.join(', ')}`); }
    else if (s.step === 'wait') { only(s, ['step', 'us'], p, err); if (!(isInt(s.us) && s.us > 0)) err(`${p}.us`, 'a pause of a stated length, whole microseconds above zero; never a wait for a time or a condition'); }
    else only(s, ['step'], p, err);
  });
  list(f.effects, `${path}.effects`, 'change', CHANGES, err, (e, p) => {
    if (e.change === 'draw') { draw(e, p, ctx, value, fieldName, err); return; }
    if (typeof e.event !== 'string' || !IDENT.test(e.event)) err(`${p}.event`, 'every effect names its event, lower_snake_case');
    // A timed value is never set to a value: a set gives its new `rate` (per second) and the rules settle it at the act's time.
    if (e.change === 'set' && ctx.state[e.field]?.type === 'timed') { only(e, ['change', 'field', 'to', 'rate', 'event'], p, err); if (!isInt(e.rate)) err(`${p}.rate`, 'a whole number: the new rate, in the field\'s unit per second; its value is settled at the act\'s time'); if (e.to !== undefined && !isInt(e.to)) err(`${p}.to`, 'a whole number: the value from the act\'s time on (leave it out to settle the value where it is)'); }
    // `by` (signed, not zero) instead of `to` adds to an int field: a count, or an amount used up (a sip)
    else if (e.change === 'set' && 'by' in e) { only(e, ['change', 'field', 'by', 'event'], p, err); if (ctx.state[e.field]?.type !== 'int') err(`${p}.field`, 'names an int state field of this kind; by adds to it'); if (!(isInt(e.by) && e.by !== 0)) err(`${p}.by`, 'a whole number, not zero'); }
    else if (e.change === 'set') { only(e, ['change', 'field', 'to', 'event'], p, err); fieldName(e.field, `${p}.field`, true); if (!('to' in e)) err(`${p}.to`, 'required'); else value(e.field, e.to, `${p}.to`, true); }
    else if (e.change === 'reparent') {
      only(e, ['change', 'what', 'into', 'event'], p, err);
      subject(e.what, `${p}.what`);
      if (e.into !== 'actor_hand' && e.into !== 'here') slot(e.into, `${p}.into`);
    } else if (e.change === 'link' || e.change === 'unlink') {
      only(e, ['change', 'link', 'from', ...(e.change === 'unlink' ? ['to'] : []), 'event'], p, err);
      linkName(e.link, `${p}.link`);
      // An unlink of the actor's may pass the link it held on (`to: {next: <role>}`, #6485): to that role's next holder,
      // or to nobody when it was the last (a turn handed on as its holder leaves).
      const nextRole = (r, at) => {
        if (!(typeof r === 'string' && r !== 'now' && r in ctx.roles && isObj(ctx.links[r]))) err(at, 'names a role of this kind (one of its links)');
        else if (isObj(ctx.links[e.link]) && ctx.links[r].from !== ctx.links[e.link].from) err(at, `a role from the same end as the link (${ctx.links[e.link].from}): the link goes to that holder's ${ctx.links[r].from}`);
      };
      if ('to' in e) {
        if (!isObj(e.to)) err(`${p}.to`, '{"next": <a role of this kind>}');
        else {
          only(e.to, ['next'], `${p}.to`, err); nextRole(e.to.next, `${p}.to.next`);
          // The pass reads the actor's place in the role (#7028): after the actor's own unlink of that role it holds
          // none, so the pass finds no next holder and only takes the link down, ending the round.
          const at = f.effects.indexOf(e);
          const first = f.effects.findIndex((o, j) => j < at && isObj(o) && o.change === 'unlink' && o.link === e.to.next && (o.from === 'actor' || o.from === 'all'));
          if (first >= 0) err(`${p}.to.next`, `pass-after-role-unlink: passed on after effects.${first} unlinks the actor's ${e.to.next}, so it finds no next holder and the round ends; put it first`);
        }
        if (e.from !== 'actor') err(`${p}.from`, 'actor: only the actor\'s own link is passed on');
      }
      // An unlink may free every end of the link on this thing (`all`: anyone takes down an out-of-date poster); it
      // writes only this thing's own links (Engine v2 T6: a link's node is its owning end). A link is the actor's, or
      // (`{next: <role>}`, #6485) the role's holder who joined next after the actor, wrapping: a turn passed round.
      // (`{arg: <name>}`, #9211) the thing the act names: this thing is tied to it, and the tie is this thing's own.
      if (e.change === 'link' && isArg(e.from)) {
        thingArg(e.from, `${p}.from`);
        const l = ctx.links[e.link];
        if (isObj(l) && l.from !== 'thing') err(`${p}.from`, `kind.tie-not-a-thing: link "${e.link}" is from ${l.from}; an act ties this thing to another by a link from "thing"`);
        else if (isObj(l) && l.audience?.rule !== 'everyone') err(`${p}.from`, `kind.tie-not-public: link "${e.link}" is not for everyone; what an act ties a thing to is seen by all who see the thing`);
      } else if (e.change === 'link' && isObj(e.from)) {
        only(e.from, ['next'], `${p}.from`, err);
        nextRole(e.from.next, `${p}.from.next`);
      } else if (!(e.from === 'actor' || (e.change === 'unlink' && e.from === 'all'))) err(`${p}.from`, e.change === 'unlink' ? 'actor, or all (every end of this link on this thing)' : 'actor, {"next": <a role of this kind>}, or {"arg": <a thing argument>}: the thing this one is tied to');
    } else if (e.change === 'create') {
      only(e, ['change', 'kind', 'into', 'set', 'event'], p, err);
      if (typeof e.kind !== 'string' || !KIND.test(e.kind)) err(`${p}.kind`, 'a kind, "namespace:name"');
      // #9535: not a slot the act names (`{"arg": ...}`): the engine refuses such a create each time it runs.
      if (e.into !== 'here' && e.into !== 'actor_hand' && !(typeof e.into === 'string' && e.into in ctx.slots)) err(`${p}.into`, 'actor_hand, here, or a slot of this kind by its name, never an argument: to let the actor choose the place, make it in the hand and put it there with a form of its own');
      // `set`: fields of the made thing chosen at the bench (a candle's shape and colour), each a value written out or a
      // value argument. They are the made kind's fields, checked against it by the check gate (refs) and by the rules.
      if ('set' in e) {
        if (!(Array.isArray(e.set) && e.set.length)) err(`${p}.set`, 'a list of {"field", "to"}: fields of the made thing');
        else {
          const seen = new Set();
          e.set.forEach((x, j) => {
            const sp = `${p}.set.${j}`;
            if (!isObj(x)) { err(sp, 'an object: {"field", "to"}'); return; }
            only(x, ['field', 'to'], sp, err);
            if (!(typeof x.field === 'string' && IDENT.test(x.field))) err(`${sp}.field`, 'names a state field of the made kind, lower_snake_case');
            else if (seen.has(x.field)) err(`${sp}.field`, `"${x.field}" is already set`);
            else seen.add(x.field);
            if (!('to' in x)) err(`${sp}.to`, 'required');
            else if (isArg(x.to)) arg(x.to, `${sp}.to`, ['value']);
            else if (!(typeof x.to === 'boolean' || isInt(x.to) || (typeof x.to === 'string' && IDENT.test(x.to)))) err(`${sp}.to`, 'a flag, a whole number, an enum value or a value argument');
          });
        }
      }
    } else if (e.change === 'remove') {
      only(e, ['change', 'what', 'event'], p, err);
      // #8219: `{"held": <kind>}`, what the actor holds of a kind (every one in its hands; none held changes nothing)
      if (isObj(e.what) && 'held' in e.what) { only(e.what, ['held'], `${p}.what`, err); if (!(typeof e.what.held === 'string' && KIND.test(e.what.held))) err(`${p}.what.held`, 'a kind, "namespace:name": what the actor holds of it is removed'); }
      else subject(e.what, `${p}.what`);
    }
    else if (e.change === 'transfer') {
      only(e, ['change', 'field', 'from', 'into', 'into_field', 'amount', 'event'], p, err);
      // The rules' own ends (#7264, #11954): the source is an int; what lands may land in a timed value, soil that dries.
      const dries = ctx.state[e.field]?.type === 'timed' && e.into === 'this' && isArg(e.from) && !('into_field' in e);
      if (ctx.state[e.field]?.type !== 'int' && !dries) err(`${p}.field`, 'names an int state field of this kind; both ends move that field (a timed one only takes: from a thing argument, into "this")');
      // #8854: `{"held": <kind>}`, out of what the actor holds of a kind, into this thing. A leave (a form that takes the
      // actor out of one role) holding none moves nothing; any other form says it needs one held, so that holding none
      // is refused in words before anything is done.
      const held = isObj(e.from) && 'held' in e.from;
      if (held) {
        only(e.from, ['held'], `${p}.from`, err);
        if (!(typeof e.from.held === 'string' && KIND.test(e.from.held))) err(`${p}.from.held`, 'a kind, "namespace:name": the amount comes out of what the actor holds of it');
        if (e.into !== 'this' || 'into_field' in e) err(`${p}.into`, '"this", the same field: an amount out of what the actor holds lands on this thing');
        const leaves = f.effects.filter(x => isObj(x) && x.change === 'unlink' && x.from === 'actor' && x.link in ctx.roles).length === 1;
        const needs = Array.isArray(f.needs) ? f.needs : [];
        if (!leaves && !needs.some(n => isObj(n) && n.need === 'hand' && n.holds === e.from.held)) err(`${p}.from`, `a form that is no leave needs {"need": "hand", "holds": "${e.from.held}"}, so that holding none is refused with a reason`);
        // #8880: room and enough count what the actor holds of the kind as the transfer moves it; after_moves does not
        if (needs.some(n => isObj(n) && n.after_moves === true)) err(`${p}.from`, 'after_moves does not count what the actor holds of a kind: take the thing as an argument ("in": "held") to need it');
      }
      for (const k of held ? ['into'] : ['from', 'into']) { if (isArg(e[k])) arg(e[k], `${p}.${k}`, ['thing']); else if (e[k] !== 'this') err(`${p}.${k}`, '"this", or a thing argument'); }
      // `into_field`: between two fields of this one thing (a portion moved from a stock into a well), one unit.
      const lands = 'into_field' in e ? e.into_field : e.field;
      if ('into_field' in e) {
        if (!(e.from === 'this' && e.into === 'this')) err(`${p}.into_field`, 'moves between two fields of this one thing: from and into are both "this"');
        if (ctx.state[e.into_field]?.type !== 'int') err(`${p}.into_field`, 'names an int state field of this kind');
        else if (e.into_field === e.field) err(`${p}.into_field`, 'a field other than field; leave it out to move one field between two things');
        else if (ctx.state[e.field]?.type === 'int' && ctx.state[e.field].unit !== ctx.state[e.into_field].unit) err(`${p}.into_field`, `"${e.field}" and "${e.into_field}" are of different units`);
      } else if (e.from === 'this' && e.into === 'this') err(`${p}.into`, 'the same thing as from: name the field it lands in with into_field');
      if (isArg(e.amount)) arg(e.amount, `${p}.amount`, ['count']);
      else if (e.amount === 'room') { if (e.into === 'this' && (dries || ctx.state[lands]?.type === 'int') && !isInt(ctx.state[lands].max)) err(`${p}.amount`, `"room" fills to the field's max; "${lands}" has none`); }
      else if (!(isInt(e.amount) && e.amount > 0)) err(`${p}.amount`, 'a whole number above zero, a count argument, or "room"');
    } else if (e.change === 'add') {
      only(e, ['change', 'field', 'by', 'event'], p, err);
      if (ctx.state[e.field]?.type !== 'int') err(`${p}.field`, 'names an int state field of this kind; add moves it by "by" as far as its min and max let it');
      if (!(isInt(e.by) && e.by !== 0)) err(`${p}.by`, 'a whole number, not zero');
    } else if (e.change === 'timer') {
      only(e, ['change', 'form', 'after_us', 'keep_pending', 'event'], p, err);
      if (ctx.forms[e.form]?.starts !== 'timer') err(`${p}.form`, 'names a form of this kind that a timer starts');
      if (isArg(e.after_us)) arg(e.after_us, `${p}.after_us`, ['duration']);
      else if (!(isInt(e.after_us) && e.after_us > 0)) err(`${p}.after_us`, 'whole microseconds above zero, or a duration argument');
      if ('keep_pending' in e && e.keep_pending !== true) err(`${p}.keep_pending`, 'true, or left out to replace a pending timer');
    } else if (e.change === 'offer') {
      only(e, ['change', 'what', 'to', 'event'], p, err);
      offered(f, e, p, ctx, err);
    }
  });
}

/** What an `offer` offers and to which role (#10932), as the world reads it (v2/crates/replica/src/kinds/handed.rs), in the
 *  same words: refused where the form is no member's act, takes its actor out of a role or does not need the kind in a
 *  hand, or where the role does not say that it is handed that kind by the actor's role. */
function offered(f, e, p, ctx, err) {
  const only1 = (v, k) => (isObj(v) && Object.keys(v).length === 1 && typeof v[k] === 'string' ? v[k] : undefined);
  if (isObj(e.what)) only(e.what, ['held'], `${p}.what`, err);
  if (isObj(e.to)) only(e.to, ['link'], `${p}.to`, err);
  const plain = (k) => k.split('@')[0], isRole = (r) => r !== 'now' && Object.hasOwn(ctx.roles, r) && isObj(ctx.roles[r]);
  const held = only1(e.what, 'held'), to = only1(e.to, 'link'), by = only1(f.who, 'link');
  if (held === undefined || !held.includes(':')) { err(`${p}.what`, '{"held": <kind>}: what the actor holds of a kind'); return; }
  if (to === undefined || !isRole(to) || !Object.hasOwn(ctx.links, to) || ctx.links[to]?.from !== 'body') { err(`${p}.to`, '{"link": <a role of this kind, from a body>}'); return; }
  if (by === undefined) { err(`${p}.to`, 'only a member hands on: the form\'s who is {"link": <its role>}'); return; }
  const same = (k) => typeof k === 'string' && plain(k) === plain(held), told = ctx.roles[to].handed;
  if (!(isObj(told) && Array.isArray(told.kinds) && told.kinds.some(same) && told.by === by)) { err(`${p}.to`, `role "${to}" does not say it is handed ${plain(held)} by "${by}": "handed": {"kinds": ["${plain(held)}"], "by": "${by}"}`); return; }
  if (!(Array.isArray(f.needs) ? f.needs : []).some((n) => isObj(n) && n.need === 'hand' && same(n.holds))) { err(`${p}.what`, `the form needs {"need": "hand", "holds": "${plain(held)}"}`); return; }
  if (f.effects.some((x) => isObj(x) && x.change === 'unlink' && (x.from === undefined || x.from === 'actor') && typeof x.link === 'string' && isRole(x.link))) err(`${p}.to`, 'a leave is always taken and hands nothing on: offer in an act before it');
}

/** A hatch: one pure function, named by the hash of its module, with the fields and arguments it reads and a step limit.
 *  `answers` is "verdict" (the form can be done only if the function says yes), {"field": <a field of this kind>} (the
 *  function's whole-number answer is that field's new value) or {"fields": [<fields of this kind>]} (a verdict, and with a
 *  yes the fields' new values, which the function writes; they take the place of the form's own sets of them). `why` names a text entry saying what no declared form could do. */
function hatch(f, path, ctx, err) {
  const p = `${path}.hatch`, h = f.hatch;
  if (!isObj(h)) { err(p, 'an object: {"module", "reads", "steps_most", "answers", "why"}'); return; }
  only(h, HATCH_KEYS, p, err);
  if (!(typeof h.module === 'string' && HATCH_MODULE.test(h.module))) err(`${p}.module`, 'the hash of the function\'s module, "prov-1220" and 64 hex digits (never the code itself)');
  if (!Array.isArray(h.reads) || h.reads.length === 0) err(`${p}.reads`, 'the fields and arguments the function reads, a list of {"field"} or {"arg"}; a hatch that reads nothing declares nothing');
  else {
    if (h.reads.length > HATCH_READS_MOST) err(`${p}.reads`, `at most ${HATCH_READS_MOST} reads`);
    const seen = new Set();
    h.reads.forEach((r, i) => {
      const rp = `${p}.reads.${i}`;
      if (!isObj(r) || Object.keys(r).length !== 1 || !('field' in r || 'arg' in r)) { err(rp, 'exactly one of {"field": <state field>} or {"arg": <argument>}'); return; }
      const key = 'field' in r ? `f:${r.field}` : `a:${r.arg}`;
      if (seen.has(key)) err(rp, 'already read; list each once');
      seen.add(key);
      if ('field' in r) {
        const t = ctx.state[r.field]?.type;
        if (!t) err(`${rp}.field`, 'names a state field of this kind');
        else if (!HATCH_FIELDS.includes(t)) err(`${rp}.field`, `a function reads whole values only: a field of type ${HATCH_FIELDS.join(', ')}, not ${t}`);
      } else {
        const t = isObj(f.takes) ? f.takes[r.arg]?.type : undefined;
        if (!t) err(`${rp}.arg`, 'names an argument in takes');
        else if (!HATCH_ARGS.includes(t)) err(`${rp}.arg`, `a function reads a count or a duration, not a ${t}`);
      }
    });
  }
  if (!(isInt(h.steps_most) && h.steps_most > 0 && h.steps_most <= HATCH_STEPS_MOST)) err(`${p}.steps_most`, `the most steps the function may take before it is stopped, a whole number from 1 to ${HATCH_STEPS_MOST}`);
  if (h.answers === 'verdict') { /* a yes or a no */ }
  else if (isObj(h.answers) && Object.keys(h.answers).length === 1 && 'field' in h.answers) {
    const t = ctx.state[h.answers.field]?.type;
    if (!t || !['bool', 'enum', 'int', 'duration'].includes(t)) err(`${p}.answers.field`, 'names a bool, enum, int or duration state field of this kind that takes the answer');
  } else if (isObj(h.answers) && Object.keys(h.answers).length === 1 && 'fields' in h.answers) {
    // A yes or a no, and with a yes the new values of these fields, which the function writes (Engine v2 #3713).
    const fs = h.answers.fields;
    if (!(Array.isArray(fs) && fs.length && new Set(fs).size === fs.length)) err(`${p}.answers.fields`, 'one or more different state fields of this kind');
    else fs.forEach((x, i) => {
      const t = ctx.state[x]?.type;
      if (!t || !['bool', 'enum', 'int', 'duration', 'list'].includes(t)) err(`${p}.answers.fields.${i}`, 'names a bool, enum, int, duration or list state field of this kind');
    });
  } else err(`${p}.answers`, '"verdict", {"field": <a state field of this kind>} or {"fields": [<state fields>]}');
  if (!(typeof h.why === 'string' && h.why in ctx.text)) err(`${p}.why`, 'names an entry of the text table: what the Soul is told when the function says no');
}

/** A draw: a table of outcomes, each a name, a weight (a whole number, or one int field of this kind), an event and the
 *  fields it sets. The world draws a whole number below the total and passes it in as data (SA-F13). */
function draw(e, p, ctx, value, fieldName, err) {
  only(e, ['change', 'outcomes'], p, err);
  if (!(Array.isArray(e.outcomes) && e.outcomes.length)) { err(`${p}.outcomes`, 'a list of outcomes, never empty'); return; }
  const names = new Set();
  e.outcomes.forEach((o, i) => {
    const op = `${p}.outcomes.${i}`;
    if (!isObj(o)) { err(op, 'an outcome is an object: {"name", "weight", "event", "set"}'); return; }
    only(o, ['name', 'weight', 'event', 'set'], op, err);
    if (!(typeof o.name === 'string' && IDENT.test(o.name))) err(`${op}.name`, 'lower_snake_case');
    else if (names.has(o.name)) err(`${op}.name`, `"${o.name}" is already an outcome of this draw`);
    else names.add(o.name);
    if (isObj(o.weight)) { only(o.weight, ['field'], `${op}.weight`, err); if (ctx.state[o.weight.field]?.type !== 'int') err(`${op}.weight.field`, 'names an int state field of this kind'); }
    else if (!(isInt(o.weight) && o.weight >= 0)) err(`${op}.weight`, 'a whole number from 0, or {"field": <an int field of this kind>}');
    if (typeof o.event !== 'string' || !IDENT.test(o.event)) err(`${op}.event`, 'every outcome names its event, lower_snake_case');
    if (!Array.isArray(o.set)) { err(`${op}.set`, 'a list of {"field", "to"} (empty if none)'); return; }
    o.set.forEach((s, j) => {
      const sp = `${op}.set.${j}`;
      if (!isObj(s)) { err(sp, 'an object: {"field", "to"}'); return; }
      only(s, ['field', 'to'], sp, err);
      fieldName(s.field, `${sp}.field`);
      if (!('to' in s)) err(`${sp}.to`, 'required'); else value(s.field, s.to, `${sp}.to`);
    });
  });
}

function list(arr, path, tag, kinds, err, each) {
  if (!Array.isArray(arr)) { err(path, 'a list (empty if none)'); return; }
  arr.forEach((x, i) => {
    const p = `${path}.${i}`;
    if (!isObj(x)) err(p, 'an object');
    else if (!kinds.includes(x[tag])) err(`${p}.${tag}`, path.startsWith('forms.') && WHEN_NAME.test(x[tag]) ? `${WHEN_REASON} ("${x[tag]}" is not a ${tag})` : `"${x[tag]}" is not in the closed list (${kinds.join(', ')}); the task that needs a new one adds it`);
    else each(x, p);
  });
}

/** Where a thing is put down (SA-F11, #2883): one closed list in `packages/form-rules/placements.json`, shared with Engine v2 E2
 *  (#2709) and E4 (#2772). A placement is `{at, anchor, facing}`: `at` one of the words, `anchor` the thing it is by (an argument
 *  of type thing, which may carry a selector), `facing` how it ends up. With `at: "facing"` the thing turns where it stands. */
export const PLACEMENTS = JSON.parse(readFileSync(new URL('../../packages/form-rules/placements.json', import.meta.url), 'utf8'));
export const PLACE_WORDS = Object.freeze(Object.keys(PLACEMENTS.words));
export const FACINGS = Object.freeze(Object.keys(PLACEMENTS.facings));
export const FRONTS = Object.freeze(['z', 'none']);
function placement(pl, path, arg, err) {
  if (!isObj(pl)) { err(path, 'an object: {"at", "anchor", "facing"}'); return; }
  only(pl, ['at', 'anchor', 'facing'], path, err);
  const anchored = (v, p) => { if (!isArg(v)) err(p, 'an argument of type thing (named, or described by a selector)'); else arg(v, p, ['thing']); };
  // A word given when the form is done: whether it needs the anchor is asked then, by place().
  if (isArg(pl.at)) { arg(pl.at, `${path}.at`, ['placement']); if (pl.anchor !== undefined) anchored(pl.anchor, `${path}.anchor`); if (pl.facing !== undefined) err(`${path}.facing`, 'a word given when the form is done takes no facing'); return; }
  const w = PLACEMENTS.words[pl.at];
  if (!w) { err(`${path}.at`, `"${pl.at}" is not a placement word; one of ${PLACE_WORDS.join(', ')}`); return; }
  if (w.anchor) { if (pl.anchor === undefined) err(`${path}.anchor`, `"${pl.at}" is by something: name its anchor`); else anchored(pl.anchor, `${path}.anchor`); }
  else if (pl.anchor !== undefined) err(`${path}.anchor`, `"${pl.at}" is by nothing; leave the anchor out`);
  if (pl.facing === undefined) return;
  if (w.turns_only) { err(`${path}.facing`, `"${pl.at}" already says which way; leave facing out`); return; }
  const f = typeof pl.facing === 'string' ? pl.facing : isObj(pl.facing) && Object.keys(pl.facing).length === 1 ? Object.keys(pl.facing)[0] : undefined;
  if (!(f in PLACEMENTS.facings)) err(`${path}.facing`, `one of ${FACINGS.join(', ')} ("toward" is {"toward": argument})`);
  else if (PLACEMENTS.facings[f].anchor) { if (!isObj(pl.facing)) err(`${path}.facing`, `"${f}" is by something: {"${f}": argument}`); else anchored(pl.facing[f], `${path}.facing.${f}`); }
  else if (typeof pl.facing !== 'string') err(`${path}.facing`, `"${f}" is by nothing: write it as a word`);
}

/** Whether a thing may be put down as a placement says, from plain data (SA-F11, #2883): the thing may be moved, the anchor
 *  is named, a front exists where the word needs one. `thing` and `anchor` are entries; `node` and `anchorNode` are the ids of
 *  the copies, and a thing is by itself only when they are one node: two chairs of one kind share an entry, not a node.
 *  Whether the spot is free and legal is the world's answer, never this one's. Returns the placement in full: the word, the
 *  anchor, how it will face, and whether it moves at all (a turn does not). */
export function place(thing, pl, {anchor, facingAnchor, node, anchorNode} = {}) {
  const no = (code, reason) => ({ok: false, code, reason});
  const w = PLACEMENTS.words[pl?.at];
  if (!w) return no('unknown_word', `"${pl?.at}" is not a placement word; one of ${PLACE_WORDS.join(', ')}`);
  const how = thing?.motion?.how;
  if (!MOTIONS.includes(how)) return no('unsaid', `${thing?.kind} does not say how it moves`);
  if (how === 'fixed') return no('fixed', `${thing.kind} is fixed: it is not put anywhere`);
  const hasFront = e => e?.geometry?.front !== 'none';
  if (w.anchor && !anchor) return no('no_anchor', `"${pl.at}" is by something: name its anchor`);
  if (w.anchor && node !== undefined && node === anchorNode) return no('self', `${thing.kind} cannot be put ${pl.at} itself`);
  if (w.front_of_anchor && !hasFront(anchor)) return no('no_front', `"${pl.at}" needs a front; ${anchor.kind} has none`);
  if (w.front_of_thing && !hasFront(thing)) return no('no_front', `"${pl.at}" turns a front; ${thing.kind} has none`);
  let facing = {kind: 'as_it_was'};
  if (pl.at === 'facing') facing = {kind: 'toward', anchor: anchor.kind};
  else if (pl.facing !== undefined) {
    const f = typeof pl.facing === 'string' ? pl.facing : Object.keys(pl.facing)[0];
    const fw = PLACEMENTS.facings[f];
    if (!fw) return no('unknown_facing', `"${f}" is not a facing; one of ${FACINGS.join(', ')}`);
    if (fw.anchor && !facingAnchor) return no('no_anchor', `"${f}" is by something: name what it faces`);
    if (fw.front_of_thing && !hasFront(thing)) return no('no_front', `"${f}" turns a front; ${thing.kind} has none`);
    facing = fw.anchor ? {kind: f, anchor: facingAnchor.kind} : {kind: f};
  }
  return {ok: true, at: pl.at, anchor: anchor?.kind ?? null, facing, moves: !w.turns_only};
}

function select(s, path, err) {
  if (!isObj(s)) { err(path, 'a selector is an object'); return; }
  only(s, ['of', 'kind', 'has', 'in', 'anchor', 'order', 'rank'], path, err);
  for (const k of Object.keys(SELECT)) if (!SELECT[k].includes(s[k])) err(`${path}.${k}`, `one of ${SELECT[k].join(', ')}`);
  const kinds = Array.isArray(s.kind) ? s.kind : [s.kind];
  if (s.kind !== undefined && !(kinds.length > 0 && kinds.every((k) => typeof k === 'string' && KIND.test(k)) && new Set(kinds).size === kinds.length)) err(`${path}.kind`, 'a kind, "namespace:name", or a list of different kinds');
  if (!(s.rank === 'last' || (isInt(s.rank) && s.rank > 0))) err(`${path}.rank`, 'a whole number from 1, or "last"');
  // `has` (#8585): only things with a state field of this name, whatever their kind (a pour into what holds water).
  if (s.has !== undefined && !(typeof s.has === 'string' && IDENT.test(s.has))) err(`${path}.has`, 'a state field name: lower case, digits and _');
}

// ---- The provisional hash ---------------------------------------------------------------------------------------
// Until Engine v2's encoding (T0) exists, the hash is SHA-256 over a canonical JSON form: sections by number, keys
// sorted, no spacing, with a purpose label in front. It is written `prov-` + multihash code 0x12, length 0x20, digest.
// It WILL change once, when the real encoding lands: nothing may store it as permanent.
export const HASH_LABEL = 'souls/kind/provisional/1\n';
export const BESIDE_LABEL = 'souls/kind-beside/provisional/1\n';

export function canonical(v) {
  if (Array.isArray(v)) return `[${v.map(canonical).join(',')}]`;
  if (isObj(v)) return `{${Object.keys(v).sort().map(k => `${JSON.stringify(k)}:${canonical(v[k])}`).join(',')}}`;
  return JSON.stringify(v);
}

const digest = (label, body) => `prov-1220${createHash('sha256').update(label + body).digest('hex')}`;

/** The kinds an entry refers to by name: what it creates and what its selectors pick among. */
export function kindRefs(entry) {
  const refs = new Set();
  const walk = v => {
    if (Array.isArray(v)) v.forEach(walk);
    else if (isObj(v)) for (const [k, x] of Object.entries(v)) { if ((k === 'kind' || k === 'holds' || k === 'held') && typeof x === 'string' && KIND.test(x)) refs.add(x); else walk(x); }
  };
  walk(entry.forms);
  for (const c of Object.values(entry.stock ?? {})) if (isObj(c) && typeof c.kind === 'string') refs.add(c.kind);
  return [...refs].sort();
}

function split(entry, resolve) {
  const meaning = {}, beside = {};
  for (const [k, v] of Object.entries(entry)) if (k !== FROM) (SECTIONS[k] >= BESIDE_FROM ? beside : meaning)[SECTIONS[k]] = v;
  // A referenced kind is covered by its own hash, so a change of meaning there renames this kind too.
  meaning.refs = kindRefs(entry).map(resolve);
  return {meaning, beside};
}

/** Hash every entry, resolving the kinds each refers to. Throws, naming them, if a referenced kind is missing or if
 *  kinds refer to each other in a circle. Returns kind name -> {ref, hash, beside}. */
export function hashKinds(entries) {
  const byName = new Map(entries.map(e => [e.kind, e]));
  const done = new Map(), visiting = [];
  const visit = name => {
    if (done.has(name)) return done.get(name).ref;
    if (visiting.includes(name)) throw new Error(`kinds refer to each other in a circle: ${[...visiting.slice(visiting.indexOf(name)), name].join(' -> ')}`);
    const entry = byName.get(name);
    if (!entry) throw new Error(`refers to a kind that is not loaded: ${name} (from ${visiting.at(-1)})`);
    visiting.push(name);
    const {meaning, beside} = split(entry, visit);
    visiting.pop();
    const hash = digest(HASH_LABEL, canonical(meaning));
    const out = {ref: `${name}@${hash}`, hash, beside: digest(BESIDE_LABEL, canonical(beside)), provisional: true};
    done.set(name, out);
    return out.ref;
  };
  for (const e of entries) visit(e.kind);
  return done;
}

/** The hatches an entry declares, one per form that names one. A kind with any waits for Engine v2 to run (SA-F9). */
export function hatchesOf(entry) {
  return Object.entries(isObj(entry?.forms) ? entry.forms : {}).filter(([, f]) => isObj(f) && isObj(f.hatch)).map(([form, f]) => ({form, ...f.hatch}));
}

export function loadDir(dir) {
  const files = [];
  const walk = p => statSync(p).isDirectory() ? readdirSync(p).sort().forEach(f => walk(join(p, f))) : p.endsWith('.json') && files.push(p);
  walk(dir);
  return files;
}

if (isMain(import.meta.url)) {
  const files = process.argv.slice(2).flatMap(loadDir);
  const rows = files.map(file => {
    const {entry, errors} = parseEntry(readFileSync(file, 'utf8'));
    return {file, entry, errors: entry ? [...errors, ...validateEntry(entry)] : errors};
  });
  // a join, and what a line hauls, are checked against the kinds they name: the library's, under the files given
  const library = loadDir(fileURLToPath(new URL('../../content/kinds', import.meta.url))).map(f => parseEntry(readFileSync(f, 'utf8')).entry).filter(isObj);
  const kinds = new Map([...library, ...rows.map(r => r.entry).filter(isObj)].map(e => [e.kind, e]));
  for (const r of rows) if (r.entry && !r.errors.length) r.errors.push(...joinErrors(r.entry, kinds), ...haulErrors(r.entry, kinds));
  let hashes = new Map(), hashError;
  try { hashes = hashKinds(rows.filter(r => !r.errors.length).map(r => r.entry)); } catch (e) { hashError = e.message; }
  for (const r of rows) console.log(JSON.stringify({file: r.file, kind: r.entry?.kind, ref: hashes.get(r.entry?.kind)?.ref, provisional: true, errors: r.errors}));
  if (hashError) console.log(JSON.stringify({error: hashError}));
  process.exitCode = rows.some(r => r.errors.length) || hashError ? 1 : 0;
}
