import { test } from 'node:test';
import assert from 'node:assert/strict';
import { edenLived } from '../../WorldEdenRealism.ts';
import { DRIP } from '../../gen-mesh/drip.ts';
import { lookFrames, type LookFrameContext } from './registry.ts';
import { resolveLook } from './record.ts';
import './index.ts';

void test('rain and dust lie on walls where the record says, never on a phone, and are gone with the look (#11531)', () => {
  const frame = lookFrames().find((f) => f.id === 'weather')!, asked = { weather: { walls: 0.5 } }, at = (tier: 'full' | 'phone', ...v: Parameters<typeof resolveLook>[1][]) => ({ record: resolveLook(tier, ...v), tier }) as unknown as LookFrameContext;
  const undo = frame.start!(at('full')); frame.frame!(at('full')); assert.deepEqual(edenLived.value.toArray(), [0, DRIP]);
  frame.frame!(at('full', asked)); assert.equal(edenLived.value.x, 0.5);
  frame.frame!(at('phone', asked)); assert.equal(edenLived.value.x, 0);
  frame.frame!(at('full', asked)); (undo as () => void)(); assert.equal(edenLived.value.x, 0);
});
