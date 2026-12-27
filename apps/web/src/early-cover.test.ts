// #11010: on a phone whose live connection is later than its world, the cover goes after two frames that were drawn (early-arrival.ts). Not while
// the first picture still leaves things out whose shader program is not ready. The page's own words run here, taken from the source.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

const source = readFileSync(new URL('./LiveWorld.tsx', import.meta.url), 'utf8');
const start = source.indexOf('if(earlyPending&&'), last = 'earlyArrival.mark();});', end = source.indexOf(last, start) + last.length;
const words = stripTypeScriptTypes(source.slice(start, end));

/** In which drawn frame the cover went (-1: in none); `whole`: from which frame on the first picture is whole (null: nobody asks). */
function goes(whole: number | null, frames = 20): number {
  let at = -1, now = 0;
  const programs = whole === null ? null : { get waiting() { return now < whole; } };
  const frame = new Function('phonePrograms', 'mount', 'abort', 'earlyArrival', 'requestAnimationFrame', `let earlyPending=2;return()=>{${words}};`)(
    programs, { current: { style: { visibility: 'visible' }, parentElement: { querySelector: () => null } } }, { signal: { aborted: false } }, { mark: () => { at = now; } }, (f: () => void) => f()) as () => void;
  for (; now < frames; now++) frame();
  return at;
}

test('the early cover goes with the second frame that is drawn, and counts none that leaves something out', () => {
  assert.ok(start > 0 && end > start);
  assert.equal(goes(null), 1, 'nobody asks for programs beside the page: as ever');
  assert.equal(goes(0), 1); assert.equal(goes(9), 10, 'two whole frames, not two frames'); assert.equal(goes(99), -1);
});
