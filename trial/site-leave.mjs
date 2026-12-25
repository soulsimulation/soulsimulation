// TRIAL, never merged (#7794): the rehearsal's take-down lets one builder leave midway. Edits tools/playtest/rack-bay/site.mjs
// in place, in a throwaway checkout: node site-leave.mjs <checkout>
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
const file = join(process.argv[2], 'tools/playtest/rack-bay/site.mjs');
let text = readFileSync(file, 'utf8');
const put = (was, now) => { if (text.split(was).length !== 2) throw Error('not found once: ' + was.slice(0, 60)); text = text.replace(was, () => now); };
put(`    let left = 0;
    const leaveAll = async () => {
      for (let i = 1; i < seats.length; i++) {
`, `    let left = 0;
    const gone = new Set();
    const leaves = async i => { gone.add(i); return call(seats[i], 'leave', activity); };
    const leaveAll = async () => {
      for (let i = 1; i < seats.length; i++) {
        if (gone.has(i)) continue;
`);
put(`      for (const [i, sequence] of acts.entries()) {
`, `      for (const [i, sequence] of acts.entries()) {
        if (gone.has(i)) continue;
`);
put('await onTakeDown?.({ site });', 'await onTakeDown?.({ site, seats, leaves, describe, clientId });');
writeFileSync(file, text);
console.log('one may leave midway');
