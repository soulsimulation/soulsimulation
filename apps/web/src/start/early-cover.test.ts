// #11010: on a phone two covers go after two frames of the page's own that were drawn: the loading card where the live connection is later than the
// world (early-arrival.ts), and the still picture of the early renderer (early-layer.ts). Neither while the first picture still leaves things out
// whose shader program is not ready. The page's own words run here, taken from the source.
import { test } from 'node:test';
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

const source = readFileSync(new URL('../world/LiveWorld.tsx', import.meta.url), 'utf8');
const words = (first: string, last: string): string => { const start = source.indexOf(first), end = source.indexOf(last, start); assert.ok(start > 0 && end > start, first); return stripTypeScriptTypes(source.slice(start, end + last.length)); };
const card = words('if(earlyPending&&', 'earlyArrival.mark();});'), still = words('if(posterFrames<2&&', 'requestAnimationFrame(removeEarlyPoster);');

/** In which drawn frame the cover went (-1: in none); `whole`: from which frame on the first picture is whole (null: nobody asks). */
function goes(cover: string, whole: number | null, frames = 20): number {
  let at = -1, now = 0;
  const programs = whole === null ? null : { get waiting() { return now < whole; } }, gone = () => { at = now; };
  const frame = new Function('phonePrograms', 'mount', 'abort', 'earlyArrival', 'earlyPosterShown', 'removeEarlyPoster', 'requestAnimationFrame', `let earlyPending=2,posterFrames=0;return()=>{${cover}};`)(
    programs, { current: { style: { visibility: 'visible' }, parentElement: { querySelector: () => null } } }, { signal: { aborted: false } }, { mark: gone }, () => at < 0, gone, (f: () => void) => f()) as () => void;
  for (; now < frames; now++) frame();
  return at;
}

for (const [name, cover] of [['the early card', card], ['the still picture', still]] as const) test(`${name} goes with the second frame that is drawn, and counts none that leaves something out`, () => {
  assert.equal(goes(cover, null), 1, 'nobody asks for programs beside the page: as ever');
  assert.equal(goes(cover, 0), 1); assert.equal(goes(cover, 9), 10, 'two whole frames, not two frames'); assert.equal(goes(cover, 99), -1);
});
