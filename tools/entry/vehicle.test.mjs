// Tests for vehicles and rides (Soul Actions SA-F14, #2884). Each test is one acceptance item of the issue.
import test from 'node:test';
import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {fileURLToPath} from 'node:url';
import * as F from './format.mjs';
import {shapeInMetres} from './look.mjs';

const root = fileURLToPath(new URL('../../', import.meta.url));
const load = p => { const {entry, errors} = F.parseEntry(readFileSync(root + p, 'utf8')); assert.deepEqual(errors, []); return entry; };
const cases = JSON.parse(readFileSync(new URL('./cases/vehicle.json', import.meta.url), 'utf8'));
const copy = v => structuredClone(v);
const refused = (entry, path, word) => {
  const errors = F.validateEntry(entry);
  assert.ok(errors.some(e => e.path === path && (!word || e.reason.includes(word))), `expected a refusal at ${path}, got ${JSON.stringify(errors)}`);
};

test('A1: a copy of a bicycle and of a rowing boat validate as vehicles', () => {
  for (const [file, ground, drive] of [['bicycle', 'level', 'saddle'], ['rowing_boat', 'deep_water', 'oars']]) {
    const e = copy(load(`content/kinds/vehicles/${file}.json`));
    assert.deepEqual(F.validateEntry(e), []);
    assert.equal(e.vehicle.ground, ground);
    assert.equal(e.vehicle.drive, drive);
    assert.equal(e.slots[drive].posture, 'sit');
    assert.equal(e.forms[e.vehicle.steer].who, 'holder');
  }
});

test('A1: a vehicle that leaves out what Engine v2 needs is refused, at the field', () => {
  const bike = load('content/kinds/vehicles/bicycle.json');
  let e = copy(bike); e.vehicle.drive = 'nowhere'; refused(e, 'vehicle.drive', 'drive seat');
  e = copy(bike); e.slots.saddle.posture = 'lie'; refused(e, 'vehicle.drive');
  e = copy(bike); e.vehicle.speed_mm_s = 0; refused(e, 'vehicle.speed_mm_s', 'above zero');
  e = copy(bike); e.vehicle.ground = 'stairs'; refused(e, 'vehicle.ground', 'deep_water');
  e = copy(bike); delete e.geometry; refused(e, 'geometry.bounds_mm', 'size');
  e = copy(bike); e.forms.steer.who = 'anyone'; refused(e, 'vehicle.steer', 'holder');
  e = copy(bike); e.vehicle.steer = 'ride'; refused(e, 'vehicle.steer');
  e = copy(bike); e.vehicle.top_speed = 3; refused(e, 'vehicle.top_speed', 'unknown key');
  e = copy(bike); e.vehicle.speed_mm_s = 5.5; refused(e, 'vehicle.speed_mm_s', 'floating-point');
  e = copy(bike); e.ride = load('content/kinds/rides/cable_car.json').ride; refused(e, 'ride', 'not both');
});

test('#4932: a driven thing has a fastest speed and a widest bend', () => {
  for (const [file, part] of [['vehicles/open_car', 'vehicle'], ['vehicles/open_bus', 'ride'], ['rides/balloon', 'ride']]) {
    const e = load(`content/kinds/${file}.json`);
    e[part].speed_mm_s = F.FASTEST_MM_S;
    assert.deepEqual(F.validateEntry(e), [], file);
    e[part].speed_mm_s += 1;
    refused(e, `${part}.speed_mm_s`, '30000 at most');
  }
  for (const [file, part] of [['open_car', 'vehicle'], ['open_bus', 'ride']]) {
    const e = load(`content/kinds/vehicles/${file}.json`);
    e[part].turn_mm = F.WIDEST_TURN_MM;
    assert.deepEqual(F.validateEntry(e), [], file);
    e[part].turn_mm += 1;
    refused(e, `${part}.turn_mm`, '1000000 at most');
  }
});

test('#4932: the car is driven over level ground from its wheel and says its tightest bend, which only a thing on level ground may', () => {
  const e = load('content/kinds/vehicles/open_car.json');
  assert.deepEqual(F.validateEntry(e), []);
  assert.deepEqual(e.vehicle, {drive: 'driver', steer: 'steer', speed_mm_s: 9000, turn_mm: 4500, ground: 'level'});
  assert.equal(Object.values(e.slots).filter(s => s.admits === 'body').length, 4);
  let x = copy(e); x.vehicle.turn_mm = 0; refused(x, 'vehicle.turn_mm', 'above zero');
  x = copy(e); x.vehicle.turn_mm = 4.5; refused(x, 'vehicle.turn_mm', 'floating-point');
  x = copy(load('content/kinds/vehicles/rowing_boat.json')); x.vehicle.turn_mm = 4500; refused(x, 'vehicle.turn_mm', 'level ground');
});

test('#4932: nothing of the car stands between where its riders get in and their places, but a sill on its floor', () => {
  const e = load('content/kinds/vehicles/open_car.json'), floor = 380, half = 140; // as wide as their legs
  for (const [name, slot] of Object.entries(e.slots)) {
    const [from, to] = [e.points[slot.stand].at_mm, slot.at_mm], out = 640; // where its own seat begins
    const between = e.looks.shape.shapes.filter(({kind, role, at, size, r, h}) => {
      const [w, hi, d] = kind === 'box' ? size : kind === 'cyl' ? [h, 2 * r, 2 * r] : [2 * r, 2 * r, 2 * r], near = Math.sign(from[0]) * at[0];
      return near + w / 2 > out && at[1] + hi / 2 > floor + 50 && Math.abs(at[2] - to[2]) < half + d / 2;
    });
    assert.deepEqual(between, [], name);
  }
});

test('A2: a copy of a cable car validates as a ride with a set trip', () => {
  const e = copy(load('content/kinds/rides/cable_car.json'));
  assert.deepEqual(F.validateEntry(e), []);
  assert.equal(e.vehicle, undefined);
  assert.deepEqual(e.ride.stops, ['valley_station', 'mountain_station']);
  assert.equal(e.ride.returns, true);
  let x = copy(e); x.ride.stops = ['valley_station']; refused(x, 'ride.stops', 'two or more');
  x = copy(e); x.ride.stops = ['valley_station', 'red_cabin']; refused(x, 'ride.stops.1', 'stand');
  x = copy(e); x.ride.seats = ['dock']; refused(x, 'ride.seats.0');
  x = copy(e); x.ride.returns = 'yes'; refused(x, 'ride.returns');
  x = copy(e); x.ride.start = 'nothing'; refused(x, 'ride.start');
  x = copy(e); x.forms.ride.starts = 'timer'; x.forms.ride.who = 'world'; refused(x, 'ride.start');
});

test('#10182: a ride whose stops lie apart says its line: what it goes along, what it calls at, how long it stands and waits', () => {
  const e = copy(load('content/kinds/vehicles/open_bus.json'));
  assert.deepEqual(F.validateEntry(e), []);
  assert.deepEqual(e.ride.line.calls_at, ['eden:tram_stop']);
  // The same section with no word of a road: one that goes along water and back.
  let x = copy(e); x.ride.line.along = ['eden:river']; x.ride.returns = true; x.ride.ground = 'deep_water'; assert.deepEqual(F.validateEntry(x), []);
  x = copy(e); x.ride.stops = ['step_1', 'step_2']; refused(x, 'ride.stops', 'unknown key');
  x = copy(e); x.ride.start = 'board'; refused(x, 'ride.start', 'unknown key');
  x = copy(e); x.ride.line = true; refused(x, 'ride.line', 'an object');
  x = copy(e); x.ride.line.along = []; refused(x, 'ride.line.along', 'drawn way');
  x = copy(e); x.ride.line.calls_at = ['core/tram-stop@1']; refused(x, 'ride.line.calls_at', 'eden:<name>');
  x = copy(e); x.ride.line.stands_ms = 1000; refused(x, 'ride.line.stands_ms', '5000');
  x = copy(e); delete x.ride.line.waits_ms; refused(x, 'ride.line.waits_ms');
  x = copy(e); x.ride.turn_mm = 0; refused(x, 'ride.turn_mm');
  x = copy(e); x.ride.ground = 'air'; refused(x, 'ride.ground', 'drawn way');
  x = copy(e); delete x.ride.returns; refused(x, 'ride.returns');
  x = copy(e); x.points.step_2.at_mm[0] = 1900; refused(x, 'ride.seats', 'one side');
  x = copy(e); x.ride.seats.pop(); refused(x, 'ride.seats', 'seat_4');
  x = copy(e); x.ride.line.hauls = []; refused(x, 'ride.line.hauls', 'coupled behind it');
  // One that hauls others along a way of its own: its riders may step off to both sides, never over an end.
  const train = copy(load('content/kinds/vehicles/locomotive.json'));
  assert.deepEqual(train.ride.line.hauls, ['eden:rail_wagon']);
  // An engine somebody set off by its old entry holds a value here: with the field gone a world keeps that old entry (#10108).
  assert.equal(train.state.under_way.n, 29);
  x = copy(train); delete x.ride.line.hauls; refused(x, 'ride.seats', 'one side');
  x = copy(train); x.points.cab_left.at_mm[0] = 0; refused(x, 'ride.seats', 'one side');
  // What a line hauls runs none of its own, whichever of the two is written later.
  const wagon = copy(load('content/kinds/vehicles/rail_wagon.json')), kinds = new Map([train, wagon, e].map(k => [k.kind, k]));
  for (const k of kinds.values()) assert.deepEqual(F.haulErrors(k, kinds), [], k.kind);
  x = copy(train); x.ride.line.hauls = [e.kind];
  assert.deepEqual(F.haulErrors(x, kinds).map(r => [r.path, r.reason.includes(e.kind)]), [['ride.line.hauls', true]]);
  x.ride.line.hauls = [x.kind]; assert.equal(F.haulErrors(x, kinds).length, 1, 'nor itself');
  x = copy(wagon); x.ride = copy(e.ride);
  assert.deepEqual(F.haulErrors(x, kinds).map(r => [r.path, r.reason.includes(train.kind)]), [['ride.line', true]]);
  // A ride with stops of its own keeps its keys: a line's are refused there.
  x = copy(load('content/kinds/rides/cable_car.json')); x.ride.turn_mm = 9000; refused(x, 'ride.turn_mm', 'unknown key');
});

test('#10926: a line may say the place it is driven from: one the world gives to nobody unasked, that one act takes', () => {
  const e = copy(load('content/kinds/vehicles/open_bus.json'));
  assert.equal(e.ride.line.driver, 'seat_4');
  assert.deepEqual(e.forms.take_the_wheel.effects.map(x => x.into), ['seat_4']);
  // Without the word it goes by itself, as the train does.
  let x = copy(e); delete x.ride.line.driver; assert.deepEqual(F.validateEntry(x), []);
  assert.equal(load('content/kinds/vehicles/locomotive.json').ride.line.driver, undefined);
  x = copy(e); x.ride.line.driver = 'seat_9'; refused(x, 'ride.line.driver', 'one body, sitting');
  x = copy(e); x.ride.line.driver = 'seat_1'; refused(x, 'ride.line.driver', 'nobody unasked');
  x = copy(e); x.slots.seat_4.by_name = 'yes'; refused(x, 'slots.seat_4.by_name', 'nobody who did not ask');
  x = copy(e); x.slots.rack = {admits: 'thing', most: 1, at_mm: [0, 0, 0], by_name: true}; refused(x, 'slots.rack.by_name', "body's slot");
  // No act may pick it for whoever leaves the place out.
  x = copy(e); x.forms.board.takes.seat.of.push('seat_4'); refused(x, 'forms.board.takes.seat.of', 'without "seat_4"');
  x = copy(e); delete x.forms.board.takes.seat.of; refused(x, 'forms.board.takes.seat.of', 'without "seat_4"');
});

test('A2b: the sailboat is a vehicle on deep water, steered from its helm at the tiller (#7376), with dismount cases', () => {
  const e = load('content/kinds/vehicles/sailboat.json');
  assert.deepEqual(F.validateEntry(e), []);
  assert.equal(e.ride, undefined);
  assert.deepEqual(e.vehicle, {drive: 'helm', steer: 'steer', speed_mm_s: 2000, ground: 'deep_water'});
  assert.equal(e.forms.steer.steps[0].at, 'tiller');
  assert.ok(cases.dismount.some(c => c.entry.endsWith('sailboat.json')));
});

test('A3: getting off where the rider could not stand or swim, or while moving, is refused by the cases, by name', () => {
  for (const c of cases.dismount) {
    const r = F.dismount(load(c.entry), {moving: c.moving, spot: c.spot});
    assert.equal(r.ok, c.ok, `${c.entry} moving=${c.moving} spot=${c.spot}: ${JSON.stringify(r)}`);
    if (!c.ok) { assert.equal(r.code, c.code); assert.ok(r.reason.includes(c.reason_has), r.reason); }
  }
  assert.equal(F.dismount(load('content/kinds/seating/bench.json'), {moving: false, spot: 'level'}).code, 'not_a_vehicle');
  assert.equal(F.dismount(load('content/kinds/vehicles/bicycle.json'), {moving: false, spot: 'lava'}).code, 'unknown_spot');
});

test('the vehicle sections are meaning: they are in the hash; a look beside is not', () => {
  const e = load('content/kinds/vehicles/bicycle.json');
  const base = F.hashKinds([e]).get(e.kind);
  const fast = copy(e); fast.vehicle.speed_mm_s = 6000;
  assert.notEqual(F.hashKinds([fast]).get(e.kind).hash, base.hash);
  const look = copy(e); look.looks = {model: 'look:bike'};
  assert.equal(F.hashKinds([look]).get(e.kind).hash, base.hash);
});

test('#4932: the page\'s library bicycle is drawn from the entry\'s own parts', () => {
  const {looks} = load('content/kinds/vehicles/bicycle.json');
  const def = JSON.parse(readFileSync(root + 'packages/world-compiler/src/core-kit/transport.json', 'utf8')).find(d => d.name === 'core-bicycle');
  const {shapes, round} = shapeInMetres(looks.shape), again = 'run node packages/world-compiler/src/core-kit/authoring/build.mjs';
  assert.deepEqual({shapes: def.make.args.shapes, round: def.make.args.round, palette: def.palette}, {shapes, round, palette: looks.shape.palette}, again);
});
