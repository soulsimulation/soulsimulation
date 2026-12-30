// #8249: a player's seat faces what it plays. A body that sits in a slot faces the thing's +z turned by the slot's
// `yaw_mdeg` (sim::slots `sat_facing`), so a stool, bench or chair a player takes on the far side of its thing names the
// turn that faces it in: a drummer faces the kit, a pianist the keys, a card player the table. Read from every entry
// with a `player` link, so a new instrument or game is checked when it is added, and from the things below, whose sitters
// face each other or the middle too but have no such link (chess names its two sides).
import test from 'node:test';
import assert from 'node:assert/strict';
import {readdirSync, readFileSync} from 'node:fs';
import {join} from 'node:path';
import {KINDS_DIR} from './check.mjs';

const entries = (dir) => readdirSync(dir, {withFileTypes: true}).flatMap((d) =>
  d.isDirectory() ? entries(join(dir, d.name)) : d.name.endsWith('.json') ? [join(dir, d.name)] : []);

const FACE_THE_MIDDLE = ['eden:chess_table', 'eden:checkers_table', 'eden:campfire', 'eden:parasol_table', 'eden:picnic_table', 'eden:see_saw'];

/** Each sitting place of a thing players play or people sit round, with how far ahead of its sitter the thing's middle lies (mm). */
function playerSeats() {
  const out = [];
  for (const file of entries(KINDS_DIR)) {
    const entry = JSON.parse(readFileSync(file, 'utf8'));
    if (!entry.links?.player && !FACE_THE_MIDDLE.includes(entry.kind)) continue;
    for (const [name, slot] of Object.entries(entry.slots ?? {})) {
      if (slot.admits !== 'body' || slot.posture !== 'sit' || !slot.at_mm) continue;
      const yaw = (slot.yaw_mdeg ?? 0) / 1000 * Math.PI / 180, [x, , z] = slot.at_mm;
      // the sitter faces (sin yaw, cos yaw) on the level; the thing's middle is at its origin
      const ahead = -x * Math.sin(yaw) - z * Math.cos(yaw), off = Math.hypot(x, z);
      out.push({kind: entry.kind, name, ahead, off});
    }
  }
  return out;
}

test('a player, or one of a ring of seats, sat off a thing\'s middle faces the thing', () => {
  const seats = playerSeats();
  for (const kind of ['eden:drum_kit', 'eden:piano', 'eden:card_table', ...FACE_THE_MIDDLE]) assert.ok(seats.some((s) => s.kind === kind), kind);
  const away = seats.filter((s) => s.off > 100 && s.ahead < s.off * 0.7).map((s) => `${s.kind} ${s.name}`);
  assert.deepEqual(away, []);
});

/** Each place from which one role does something to another that must be taken (a throw to whoever stands at the other end),
 *  with how far to the side of straight ahead the nearest of the other's places is, degrees (#12206). */
function towardOthers(entry) {
  const at = (role) => (entry.roles?.[role]?.places?.in === 'this' ? entry.roles[role].places.slots ?? [] : []).map((name) => entry.slots?.[name]).filter((slot) => slot?.at_mm);
  return Object.entries(entry.forms ?? {}).flatMap(([form, {who, needs = []}]) => needs
    .filter((n) => n.need === 'linked' && n.end === undefined && who?.link && n.link !== who.link && at(n.link).length)
    .flatMap((n) => at(who.link).map((slot) => ({ kind: entry.kind, form, aside: Math.min(...at(n.link).map((o) =>
      Math.abs((Math.atan2(o.at_mm[0] - slot.at_mm[0], o.at_mm[2] - slot.at_mm[2]) * 180 / Math.PI - (slot.yaw_mdeg ?? 0) / 1000 + 540) % 360 - 180))) }))));
}

test('whoever does something to another at a thing has them in front, from their own place', () => {
  const all = entries(KINDS_DIR).flatMap((file) => towardOthers(JSON.parse(readFileSync(file, 'utf8'))));
  assert.ok(all.some((t) => t.kind === 'eden:frisbee'), 'eden:frisbee');
  assert.deepEqual(all.filter((t) => t.aside > 60).map((t) => `${t.kind} ${t.form}`), []);
});
