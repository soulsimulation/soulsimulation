// Counts of the world's own log of refusals it sent (trial only): one line each, tab-separated: reason, stand, step, words.
import { readFileSync } from 'node:fs';
const rows = readFileSync(process.argv[2], 'utf8').split('\n').filter((l) => l.startsWith('ANSWER9480\t')).map((l) => l.split('\t').slice(1));
const id = /[0-9a-f]+:\d+/g, kind = ([, stand, step]) => (step.startsWith('Some(Act') ? 'act' : step.startsWith('Some(Wait') ? 'wait' : step.startsWith('Some(Find') ? 'find' : stand === 'true' ? 'stand only' : 'none');
const table = (xs) => { const o = {}; for (const r of xs) { const k = r[0]; o[k] ??= { n: 0, 'says next': 0, act: 0, wait: 0, find: 0, 'stand only': 0, none: 0 }; o[k].n++; o[k][kind(r)]++; if (/next: /.test(r[3] ?? '')) o[k]['says next']++; } return o; };
const sum = (o) => Object.values(o).reduce((a, b) => { for (const k in b) a[k] = (a[k] ?? 0) + b[k]; return a; }, {});
const seen = new Map(); for (const r of rows) seen.set(`${r[0]}|${(r[3] ?? '').replace(id, '<id>').replace(/\d+/g, 'N')}`, r);
const all = table(rows), one = table([...seen.values()]);
console.log('ALL', JSON.stringify(sum(all))); console.table(all); console.log('DISTINCT', JSON.stringify(sum(one))); console.table(one);
let off = 0; for (const r of rows) { const w = /next: (?:(\w+)|wait (\d+) s)/.exec((r[3] ?? '').slice((r[3] ?? '').lastIndexOf('next: '))), a = /act: Name\("(\w+)"\)/.exec(r[2])?.[1]; if (a && w?.[1] !== a) { off++; console.log('STEP NOT THE WORDS', r.join(' | ')); } }
console.log('steps that are not what the words say:', off);
for (const [, r] of seen) console.log(`${kind(r)}\t${r[0]}\t${(r[3] ?? '').replace(id, '<id>')}\t${r[2].replace(/Id\([^)]*\)/g, '<id>').slice(0, 300)}`);
