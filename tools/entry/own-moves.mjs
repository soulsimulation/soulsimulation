// A world's own movements (#10933): the `moves` section of an entry a creator defines, `{<name>: <movement>}`. A movement
// is a `souls-move/1` record (move.mjs) without its `format` and `move`, and beside it `draw`, its drawing: made of keys, or
// one of the character's clips. This is the author's check. The world makes the same one when the entry is defined
// (v2/crates/replica/src/kinds/own_moves.rs), in the same words: both are tested against
// packages/form-rules/cases/words/own-moves.json, and both read their limits from content/own-moves.json.
//
//   node tools/entry/own-moves.mjs <entry.json>     what is wrong with its movements, a line each; exit 1 when anything is
import {readFileSync} from 'node:fs';
import {isMain} from '../lib/is-main.mjs';

export const RULES = JSON.parse(readFileSync(new URL('../../content/own-moves.json', import.meta.url), 'utf8'));
const {limits: L, values: VALUES} = RULES;
const CLASSES = ['locomotion', 'manipulator', 'gaze', 'voice'];
/** A movement of another kind: `<its kind's full name>/<movement>`. */
export const FULL = {test: n => { const m = /^[A-Za-z0-9_.\/-]+:[A-Za-z0-9_.:\/-]+@[0-9a-f]+\/([^/]*)$/.exec(n); return m !== null && spelled(m[1]); }};

const isObj = v => v !== null && typeof v === 'object' && !Array.isArray(v);
const whole = (v, [least, most]) => Number.isSafeInteger(v) && v >= least && v <= most;
/** An object's keys in order, as a definition's record keeps them. */
const keysOf = v => (isObj(v) ? Object.keys(v).sort() : []);
const spelled = n => /^[a-z][a-z0-9_]*$/.test(n) && n.length <= L.name;
/** A name as a refusal shows it: its start, in quotes, with nothing in it but what may stand in a name. */
const shown = n => `"${[...n].slice(0, L.name).map(c => (/[A-Za-z0-9_:@/.-]/.test(c) ? c : '?')).join('')}"`;
/** In a key, in place of a hand's numbers: it is at the point of the thing that the step names (#11060). */
const POINT = 'point';
const atPoint = key => (Array.isArray(key?.hands) ? key.hands.flatMap((h, j) => (h === POINT ? [j] : [])) : []);
/** Whether movement `m` goes to a point of the thing. */
const toPoint = m => Array.isArray(m?.draw?.keys) && m.draw.keys.some(k => atPoint(k).length > 0);
const known = n => RULES.common.includes(n) || RULES.engine.includes(n);

/** What is wrong with one movement, the first thing, as `path: why`; null when nothing is. */
export function movementWrong(name, m) {
  if (!spelled(name)) return `moves.${shown(name)}: a name is a small letter, then small letters, digits and _, at most ${L.name}`;
  const p = `moves.${name}`;
  if (known(name)) return `${p}: there is a common movement of that name; give this one another`;
  if (!isObj(m)) return `${p}: a table: how it goes and, in "draw", how it looks`;
  for (const k of ['contact', 'ground', 'round']) if (m[k] !== undefined) return `${p}.${k}: a movement of a world's own moves one body, where it stands: no contact, no round, and none on the ground`;
  const extra = keysOf(m).find(k => !['blocks', 'cancels_on', 'claims', 'draw', 'effector', 'phases', 'reach_mm', 'seated', 'uses_held'].includes(k));
  if (extra !== undefined) return `${p}: ${shown(extra)} is not a key it holds`;
  for (const k of ['claims', 'blocks']) {
    const l = m[k];
    if (!(Array.isArray(l) && l.length > 0 && l.every((c, i) => CLASSES.includes(c) && l.indexOf(c) === i))) return `${p}.${k}: a list of ${CLASSES.join(', ')}, each at most once`;
  }
  const c = m.cancels_on;
  if (!(Array.isArray(c) && c.includes('claim_taken') && c.every(x => x === 'claim_taken' || x === 'out_of_reach'))) return `${p}.cancels_on: a list with claim_taken in it: the Soul can always do something else`;
  if (m.effector !== 'hand' && m.effector !== 'aim') return `${p}.effector: hand or aim`;
  const reach = L.reach_mm[m.effector];
  if (!whole(m.reach_mm, [1, reach])) return `${p}.reach_mm: whole millimetres from 1 to ${reach}`;
  if (!isObj(m.phases)) return `${p}.phases: start_up_us, slide_us if it has a middle, and recovery_us`;
  if (keysOf(m.phases).some(k => !['recovery_us', 'slide_us', 'start_up_us'].includes(k))) return `${p}.phases: start_up_us, slide_us if it has a middle, and recovery_us; it ends by itself, so nothing holds`;
  for (const k of ['start_up_us', 'recovery_us']) if (m.phases[k] === undefined) return `${p}.phases.${k}: required`;
  for (const k of keysOf(m.phases)) if (!whole(m.phases[k], [1, L.us[1]])) return `${p}.phases.${k}: whole microseconds from 1 to ${L.us[1]}`;
  const us = Object.values(m.phases).reduce((a, b) => a + b, 0);
  if (!whole(us, L.us)) return `${p}.phases: from ${L.us[0]} to ${L.us[1]} microseconds in all`;
  for (const k of ['seated', 'uses_held']) if (m[k] !== undefined && typeof m[k] !== 'boolean') return `${p}.${k}: true or false`;
  return drawingWrong(`${p}.draw`, m, us);
}

function drawingWrong(p, m, us) {
  const d = m.draw, claims = c => m.claims.includes(c);
  if (d === undefined) return `${p}: required: what nobody can see is no movement`;
  if (!isObj(d)) return `${p}: a table: keys, or a clip`;
  for (const k of ['hold', 'pair', 'pose', 'toss']) if (d[k] !== undefined) return `${p}.${k}: it is drawn by keys or by a clip, on one body: no pose, hold, toss or pair`;
  if ((d.keys !== undefined) === (d.clip !== undefined)) return `${p}: keys or a clip, one of the two`;
  const extra = keysOf(d).find(k => !(d.clip !== undefined ? ['body', 'clip', 'fit_us', 'mode'] : ['keys', 'loop']).includes(k));
  if (extra !== undefined) return `${p}: ${shown(extra)} is not a key it holds`;
  if (d.clip !== undefined) {
    if (!RULES.clips.includes(d.clip)) return `${p}.clip: one of ${RULES.clips.join(', ')}`;
    if (d.mode !== 'loop' && d.mode !== 'once') return `${p}.mode: loop or once`;
    if (d.body !== 'stand') return `${p}.body: stand`;
    if (d.fit_us !== undefined && !(d.mode === 'once' && whole(d.fit_us, [1, us]))) return `${p}.fit_us: for a clip played once: whole microseconds from 1 to the movement's ${us}`;
    if (!['locomotion', 'manipulator', 'gaze'].every(claims)) return `${p}.clip: a clip moves the whole body, so the movement claims locomotion, manipulator and gaze`;
    return null;
  }
  if (d.loop !== undefined && typeof d.loop !== 'boolean') return `${p}.loop: true or false`;
  if (!(Array.isArray(d.keys) && d.keys.length >= 1 && d.keys.length <= L.keys)) return `${p}.keys: a list of 1 to ${L.keys} keys`;
  let before, shape, touch; // the hand at the point, and its first and last key there
  for (const [i, key] of d.keys.entries()) {
    const at = `${p}.keys.${i}`;
    if (!isObj(key)) return `${at}: a table`;
    const odd = keysOf(key).find(k => !['at_permille', 'curl_permille', 'hands', ...Object.keys(VALUES)].includes(k));
    if (odd !== undefined) return `${at}: ${shown(odd)} is not a key it holds`;
    if (!whole(key.at_permille, [0, 1000])) return `${at}.at_permille: a whole thousandth of the movement, from 0 to 1000`;
    if (before !== undefined && (key.at_permille - before) * us < L.key_gap_us * 1000) return `${at}.at_permille: keys stand in order, at least ${L.key_gap_us} microseconds apart`;
    before = key.at_permille;
    const h = key.hands;
    const goal = x => x === null || x === POINT || RULES.places.includes(x) || (Array.isArray(x) && x.length === 3 && x.every(n => whole(n, [-1_000_000, 1_000_000])));
    if (!(h === null || (Array.isArray(h) && h.length === 2 && h.every(goal)))) return `${at}.hands: null, or [left, right], each null, or [forward, outward, up] in whole millimetres from its shoulder, or a place on its own body: ${RULES.places.join(', ')}, or "${POINT}" of the thing`;
    const s = h === null ? '--' : h.map(x => (x === null ? '-' : 'x')).join('');
    if (shape !== undefined && s !== shape) return `${at}.hands: a hand has a place in every key or in none`;
    shape = s;
    for (const j of [0, 1]) if (Array.isArray(h?.[j]) && h[j].reduce((a, n) => a + n * n, 0) > L.hand_mm ** 2) return `${at}.hands.${j}: a hand goes at most ${L.hand_mm} mm from its shoulder`;
    if (s !== '--' && !claims('manipulator')) return `${at}.hands: it moves a hand, so the movement claims manipulator`;
    if (key.curl_permille !== undefined) {
      const q = key.curl_permille;
      if (!(Array.isArray(q) && q.length === 2 && q.every(n => whole(n, [0, 1000])))) return `${at}.curl_permille: [left, right], how far each hand is closed, from 0 to 1000`;
      if ([0, 1].some(j => q[j] > 0 && s[j] !== 'x')) return `${at}.curl_permille: only a hand that has a place in this key is closed`;
    }
    for (const [k, v] of Object.entries(VALUES)) {
      if (key[k] === undefined) continue;
      if (!whole(key[k], v.range)) return `${at}.${k}: a whole number from ${v.range[0]} to ${v.range[1]}`;
      if (!claims(v.claims)) return `${at}.${k}: it moves the ${v.claims === 'gaze' ? 'head' : 'body'}, so the movement claims ${v.claims}`;
    }
    for (const hand of atPoint(key)) {
      if (touch && !(touch[0] === hand && touch[2] + 1 === i)) return `${at}.hands: one hand goes to the point, once: the keys that say "${POINT}" are next to each other, for the same hand`;
      touch = [hand, touch?.[1] ?? i, i];
    }
  }
  if (d.loop === true && d.keys.length > 1 && (d.keys[0].at_permille + 1000 - before) * us < L.key_gap_us * 1000) return `${p}.keys: in a loop the last key is at least ${L.key_gap_us} microseconds before the first comes round again`;
  if (touch) {
    const [, from, to] = touch, start = m.phases.start_up_us, said = d.keys[from].at_permille;
    if (m.effector !== 'hand') return `${p}.keys.${from}.hands: a movement to a point reaches with the hand: "effector": "hand"`;
    if (d.loop === true) return `${p}.loop: a movement to a point goes there once; write the step again for each time`;
    if (from === 0 || to + 1 === d.keys.length) return `${p}.keys: the hand comes to the point from a key before it and goes on to one after it`;
    if (Math.abs(said * us - start * 1000) * 2 > us) return `${p}.keys.${from}.at_permille: the hand is at the point when start_up_us ends, at ${Math.floor((start * 2000 + us) / (us * 2))}, not at ${said}`;
  }
  return null;
}

/** How far apart two names are: letters to put in, take out or change. */
function apart(a, b) {
  let row = Array.from({length: b.length + 1}, (_, j) => j);
  for (let i = 1; i <= a.length; i++) {
    const next = [i];
    for (let j = 1; j <= b.length; j++) next.push(Math.min(next[j - 1] + 1, row[j] + 1, row[j - 1] + (a[i - 1] === b[j - 1] ? 0 : 1)));
    row = next;
  }
  return row[b.length];
}

/** The three known names nearest to `n`: this entry's own and the common ones. */
export function nearest(n, own) {
  const cut = n.slice(0, L.name);
  return [...new Set([...own, ...RULES.common])].map(x => [apart(cut, x), x]).sort((a, b) => a[0] - b[0] || (a[1] < b[1] ? -1 : 1)).slice(0, 3).map(x => x[1]);
}

/** Every place of an entry that names a movement, in the order the world asks them: `[path of the name, name, path of the
 *  step or role that has it, that step or role, its place among the movements of its role (from 1; 0 for a step's), what
 *  the act takes]`. */
function* namings(entry) {
  for (const f of keysOf(entry.forms)) {
    const form = entry.forms[f];
    if (!isObj(form)) continue;
    const parts = [[`forms.${f}`, form.steps], ...(Array.isArray(form.stages) ? form.stages : []).map((s, i) => [`forms.${f}.stages.${i}`, s?.steps])];
    for (const [p, steps] of parts) for (const [i, s] of (Array.isArray(steps) ? steps : []).entries()) if (isObj(s) && s.move !== undefined) yield [`${p}.steps.${i}.move`, s.move, `${p}.steps.${i}`, s, 0, form.takes];
  }
  for (const r of keysOf(entry.roles)) {
    const role = entry.roles[r], at = `roles.${r}`;
    if (!isObj(role)) continue;
    if (role.move !== undefined) yield [`${at}.move`, role.move, at, role, 1];
    for (const [i, n] of listed(role).entries()) yield [`${at}.moves.${i}`, n, at, role, i + 1];
  }
}

/** The movements a role makes one after the other (`moves`, #10932); none for a role with one or none. */
const listed = role => (Array.isArray(role?.moves) ? role.moves : []);

/** What is wrong with the lists of movements of the roles, the names in them apart: how long each is, and that it stands
 *  alone and off the beat. */
function inOrderWrong(roles) {
  const [least, most] = L.in_order, beat = keysOf(roles).some(r => roles[r]?.on_beat === true);
  for (const r of keysOf(roles)) {
    const role = roles[r], p = `roles.${r}.moves`;
    if (!isObj(role) || role.moves === undefined) continue;
    if (!(listed(role).length >= least && listed(role).length <= most)) return `${p}: a list of ${least} to ${most} movements, made in that order; for one alone say "move"`;
    if (role.move !== undefined) return `${p}: "move" or "moves", not both`;
    if (beat) return `${p}: movements in order are made off the beat; leave "on_beat" out of every role`;
  }
  return null;
}

/** On which beats of its round a role starts its movements, each with how many beats there are to its next start: `[[beat,
 *  beats to the next], ...]`, over the end of the round too (#11547). */
const starts = ({beats, at}) => at.map((b, i) => [b, (at[i + 1] ?? at[0] + beats) - b]);

/** What is wrong with the rounds of the roles (#11547), the movements in them apart: `"round": {"beats": 8, "at": [0, 4]}`
 *  has the first movement start on beat 0 of eight and the second on beat 4, by the world's own beat. */
function roundWrong(roles) {
  const {beats: most, apart} = RULES.round, some = keysOf(roles).some(r => roles[r]?.round !== undefined);
  for (const r of keysOf(roles)) {
    const role = roles[r], p = `roles.${r}.round`, moves = role?.move !== undefined || role?.moves !== undefined;
    if (!isObj(role)) continue;
    if (role.round === undefined) {
      if (some && moves) return `roles.${r}: another role moves in a round, so this one says its round too`;
      continue;
    }
    const {round: q} = role;
    if (!moves) return `${p}: name what is made, "move" or "moves"`;
    if (role.on_beat !== undefined) return `roles.${r}.on_beat: a round is on the beat already; leave it out`;
    if (keysOf(q).join() !== 'at,beats') return `${p}: {"beats": how many beats, "at": on which of them each movement starts}`;
    if (!whole(q.beats, most)) return `${p}.beats: a whole number, ${most[0]} to ${most[1]}; the world has two beats a second`;
    if (!(Array.isArray(q.at) && q.at.length > 0 && q.at.every((b, i) => whole(b, [i ? q.at[i - 1] + 1 : 0, q.beats - 1])))) return `${p}.at: beats of the round, counted from 0, each later than the one before, below ${q.beats}`;
    const n = role.moves !== undefined ? listed(role).length : 1;
    if (q.at.length !== n) return `${p}.at: a beat for each movement: ${n}, not ${q.at.length}`;
    for (const [b, gap] of starts(q)) {
      if (gap < apart[0]) return `${p}.at: from beat ${b} to the next start is less than a second; at least ${apart[0]} beats`;
      if (gap > apart[1]) return `${p}.at: from beat ${b} to the next start are ${gap} beats; at most ${apart[1]}`;
    }
  }
  return null;
}

/** What is wrong with movement `nth` (from 1) of a role as part of its round, `us` how long it lasts: undefined for one
 *  this record alone does not know, a movement of another kind. */
function inRoundWrong(named, role, nth, bare, us) {
  if (role.round === undefined) return null;
  if (RULES.holds.includes(bare)) return `${named}: ${bare} lasts until somebody leaves, so it stands in no round`;
  if (RULES.engine.includes(bare)) return `${named}: ${bare} is how a body stays, so it stands in no round`;
  if (RULES.touches.includes(bare)) return `${named}: ${bare} touches another Soul; a round is made by each at their own place`;
  const [, gap] = starts(role.round)[nth - 1], beat = RULES.round.beat_us;
  return us > gap * beat ? `${named}: this movement takes ${Math.ceil(us / beat)} beats and the next one starts after ${gap}; give it more, or a shorter one` : null;
}

/** Whether a step's `at` is a place of the kind's own thing (#11060): a name, or an argument that chooses among them. */
const ownPlace = (at, takes) => !isObj(at) || at.arg === undefined || (typeof at.arg === 'string' && isObj(takes) && Object.hasOwn(takes, at.arg) && ['part', 'field'].includes(takes[at.arg]?.type));

/** What is wrong with an entry's own movements and with every movement it names, the first thing as `path: why`, or null. */
export function ownMovesWrong(entry) {
  if (!isObj(entry)) return null;
  const table = entry.moves;
  if (table !== undefined && !(isObj(table) && keysOf(table).length >= 1 && keysOf(table).length <= L.moves)) return `moves: a table of 1 to ${L.moves} movements`;
  if (table !== undefined && typeof entry.kind === 'string' && [...entry.kind].length > L.kind) return `kind: a kind with movements of its own has a name of at most ${L.kind} letters`;
  for (const n of keysOf(table)) { const why = movementWrong(n, table[n]); if (why) return why; }
  const wrong = inOrderWrong(entry.roles) ?? roundWrong(entry.roles);
  if (wrong) return wrong;
  const longest = Math.max(0, ...keysOf(entry.roles).map(r => listed(entry.roles[r]).length));
  for (const [named, n, p, s, nth, takes] of namings(entry)) {
    const role = nth > 0;
    if (typeof n !== 'string') return `${named}: names a movement`;
    const bare = n.replace(/^souls:/, '');
    const lasts = isObj(table) && Object.hasOwn(table, n) ? Object.values(table[n].phases).reduce((a, b) => a + b, 0) : RULES.common_us[bare];
    const off = role ? inRoundWrong(named, s, nth, bare, lasts) : null;
    if (off) return off;
    if (role && nth < longest && RULES.holds.includes(bare)) return `${named}: ${bare} lasts until somebody leaves, so no role has a movement after it`;
    if (n.includes(':')) {
      if (!FULL.test(n) && !(n.startsWith('souls:') && known(n.slice(6)))) return `${named}: ${shown(n)} names no movement; one of another kind is written with that kind's full name, <namespace>:<kind>@<hash>/<movement>`;
      if (!FULL.test(n)) continue;
    } else if (!(isObj(table) && Object.hasOwn(table, n))) {
      if (known(n)) continue;
      return `${named}: there is no movement ${shown(n)}; nearest: ${nearest(n, keysOf(table)).join(', ')}`;
    }
    const goes = isObj(table) && Object.hasOwn(table, n) && toPoint(table[n]);
    if (role && goes) return `${named}: this movement goes to a point, and only a step names one, with "at"`;
    if (role) continue;
    if (s.step !== 'move') return `${named}: only a move step is made with a movement of a world's own`;
    if (goes && s.at === undefined) return `${p}.at: this movement goes to a point of the thing: name it`;
    // A repeated step is one long record, over which the page lays the keys once: the hand would miss the contact.
    if (goes && s.for_s !== undefined) return `${p}.for_s: a movement to a point goes there once; write the step again for each time`;
    if (goes && !ownPlace(s.at, takes)) return `${p}.at: this movement goes to a point of the kind's own thing: name one, or take an argument of type part or field`;
    if (s.at !== undefined && !goes) return `${p}.at: a movement of a world's own is made where the body stands; leave "at" out, say "point" in its keys, or make a common one there (touch, press, stroke)`;
  }
  return null;
}

if (isMain(import.meta.url)) {
  const why = ownMovesWrong(JSON.parse(readFileSync(process.argv[2], 'utf8')));
  console.log(why ?? 'ok');
  process.exit(why ? 1 : 0);
}
