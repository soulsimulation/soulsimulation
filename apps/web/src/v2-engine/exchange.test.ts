// The ball of a rally: drawn from what each player's record says of the last hit (state `exchange`), never from the turn alone.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import type { SampledEntity } from '../../../../mars/viewer/engine/take/replay.ts';
import { DT } from './tick.ts';
import { WorldGames, flightAt } from '../WorldGames.ts';

const CONTACT = 1_000_000_000;
const side = (x: number, yaw: number, exchange: object | undefined) => ({ p: [x, 0, 0], yaw, activity: 'idle', state: exchange ? { exchange } : {} }) as unknown as SampledEntity;
/** Two on a court `seconds` after the first one's hit, `other` changing what the second one's record says. */
function ballAt(seconds: number, other: object = {}, host = 'court') {
  const games = new WorldGames(), hit = side(-6, 0, { host, count: 3, ready: false, contact: CONTACT, arriving: null });
  games.update({ a: hit, b: side(6, Math.PI, { host: 'court', count: 3, ready: true, contact: null, arriving: null, ...other }) }, (CONTACT / 1e6 + seconds) / DT);
  return games.group.children.map((m) => m.position.toArray());
}

test('one ball crosses the middle above the net, comes down on the other side and is gone', () => {
  const [[x, y]] = ballAt(0.875);
  assert.ok(Math.abs(x) < 0.5 && y > 1, `at the net: ${x}, ${y}`);
  assert.equal(ballAt(1.9).length, 0, 'nobody answers: the flight is not drawn twice');
  const a = side(-6, 0, undefined), b = side(6, Math.PI, undefined);
  assert.ok(Math.abs(flightAt(a, b, 1.04)![1] - 0.075) < 1e-3, 'it bounces once');
  assert.equal(flightAt(a, b, -0.01), null);
  assert.equal(flightAt(a, b, 1.51), null);
});

test('no ball before the hit, between two courts, over a missed count, or for people with no rally on record', () => {
  assert.equal(ballAt(-0.3).length, 0);
  assert.equal(ballAt(0.5, {}, 'another court').length, 0);
  assert.equal(ballAt(0.5, { count: 4 }).length, 0);
  const games = new WorldGames();
  games.update({ a: side(-6, 0, undefined), b: side(6, 0, undefined) }, CONTACT / 1e6 / DT);
  assert.equal(games.group.children.length, 0);
});
