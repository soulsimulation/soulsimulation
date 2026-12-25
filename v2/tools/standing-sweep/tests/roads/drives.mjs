// MEASURE ONLY (#4932): the town's template with its highway and its streets driven both ways, each on its right.
import { readFileSync, writeFileSync } from 'node:fs';
const t = JSON.parse(readFileSync(process.argv[2], 'utf8'));
const names = [];
for (const b of t.batches) for (const o of b.ops) if (o.op === 'place' && ['core/street@1', 'core/road@1'].includes(o.def) && (o.name === 'highway-111' || o.about?.kind === 'street')) { o.params = { ...o.params, drive: 'both' }; names.push(o.name); }
writeFileSync(process.argv[3], JSON.stringify(t));
console.log(`${names.length} driven: ${names.join(' ')}`);
