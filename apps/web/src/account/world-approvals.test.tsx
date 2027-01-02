import { test } from 'node:test';
import assert from 'node:assert/strict';
import type { AuthCtx } from '../hud/Shell.tsx';

// the page's world is read once, as its code loads: so the window stands before the import
const at = (search: string) => Object.defineProperty(globalThis, 'location', { value: new URL(`https://soul.game/w/eden/${search}`), configurable: true });
at('');
Object.assign(globalThis, { window: Object.assign(new EventTarget(), { location, __simConfig: { v2Stream: '/s/eden/', v2Gateway: '/gateway', v2Directory: '/directory' } }) });
const { WorldApprovals } = await import('./WorldApprovals.tsx');

test('requests that wait for the signed-in person are not in a page that goes out as a stream', () => {
  const card = (authed: boolean) => WorldApprovals({ auth: { authed } as AuthCtx });
  assert.ok(card(true), 'the ordinary page shows them'); assert.equal(card(false), null);
  at('?onair=1&chat=1'); assert.equal(card(true), null, 'on air nothing is asked for, not only hidden');
});
