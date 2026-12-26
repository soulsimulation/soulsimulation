// What holds a Node process's or a page's memory: a V8 heap snapshot's largest holders, by what they retain; with an
// earlier snapshot of the same process, what is new since, by kind and by what holds it.
//   node --max-old-space-size=12000 heap.mjs <file.heapsnapshot> [most] [--since <earlier.heapsnapshot>]
import { readFileSync } from 'node:fs';
const args = process.argv.slice(2), sinceAt = args.indexOf('--since'), since = sinceAt < 0 ? null : args.splice(sinceAt, 2)[1];
const [file, most = '40'] = args, TOP = Number(most);
/** A snapshot read as bytes: a page's is longer than the longest string Node makes. */
function load(path) {
  const b = readFileSync(path), at = (key) => { const i = b.indexOf(`"${key}":[`); if (i < 0) throw new Error(`${path}: no ${key}`); return i + key.length + 4; };
  const ints = (key, n) => { const out = new Float64Array(n); let i = at(key), k = 0, v = 0, on = false; for (; ; i++) { const c = b[i]; if (c >= 48 && c <= 57) { v = v * 10 + c - 48; on = true; } else { if (on) { out[k++] = v; v = 0; on = false; } if (c === 93) break; } } if (k !== n) throw new Error(`${path}: ${k} of ${n} ${key}`); return out; };
  const headEnd = b.indexOf('"nodes":['), snapshot = JSON.parse(`${b.subarray(0, headEnd).toString().trimEnd().replace(/,$/, '')}}`).snapshot, m = snapshot.meta;
  const strings = () => { const out = []; let i = at('strings'); while (i < b.length) { while (b[i] !== 34 && b[i] !== 93) i++; if (b[i] === 93) break; let j = i + 1; while (b[j] !== 34) j += b[j] === 92 ? 2 : 1; out.push(j - i > 400 ? b.subarray(i + 1, i + 200).toString('latin1') : JSON.parse(b.subarray(i, j + 1).toString())); i = j + 1; } return out; };
  return { snapshot, nodes: ints('nodes', snapshot.node_count * m.node_fields.length), edges: ints('edges', snapshot.edge_count * m.edge_fields.length), strings: strings() };
}
const s = load(file), m = s.snapshot.meta, N = m.node_fields.length, E = m.edge_fields.length;
const n = s.nodes, e = s.edges, str = s.strings, types = m.node_types[0], etypes = m.edge_types[0], count = n.length / N;
const F = Object.fromEntries(m.node_fields.map((f, i) => [f, i])), G = Object.fromEntries(m.edge_fields.map((f, i) => [f, i]));
const first = new Uint32Array(count + 1);
for (let i = 0; i < count; i++) first[i + 1] = first[i] + n[i * N + F.edge_count];
const name = (i) => `${types[n[i * N + F.type]]}:${str[n[i * N + F.name]].slice(0, 70)}`, self = (i) => n[i * N + F.self_size];
const label = (k) => { const t = etypes[e[k * E + G.type]], v = e[k * E + G.name_or_index]; return t === 'element' || t === 'hidden' ? `[${v}]` : str[v]; };
const strong = (k) => etypes[e[k * E + G.type]] !== 'weak';
// Post order from the root, then the dominator of each node (Cooper, Harvey and Kennedy).
const order = new Int32Array(count).fill(-1), post = [], seen = new Uint8Array(count), at = Uint32Array.from(first.subarray(0, count)), stack = [0];
seen[0] = 1;
while (stack.length) {
  const v = stack[stack.length - 1]; let went = false;
  while (at[v] < first[v + 1]) { const k = at[v]++; if (!strong(k)) continue; const w = e[k * E + G.to_node] / N; if (!seen[w]) { seen[w] = 1; stack.push(w); went = true; break; } }
  if (!went) { stack.pop(); order[v] = post.length; post.push(v); }
}
const indeg = new Uint32Array(count + 1);
for (let v = 0; v < count; v++) if (seen[v]) for (let k = first[v]; k < first[v + 1]; k++) if (strong(k)) indeg[e[k * E + G.to_node] / N + 1]++;
for (let i = 0; i < count; i++) indeg[i + 1] += indeg[i];
const preds = new Uint32Array(indeg[count]), via = new Uint32Array(indeg[count]), fill = Uint32Array.from(indeg);
for (let v = 0; v < count; v++) if (seen[v]) for (let k = first[v]; k < first[v + 1]; k++) if (strong(k)) { const w = e[k * E + G.to_node] / N; preds[fill[w]] = v; via[fill[w]++] = k; }
const dom = new Int32Array(count).fill(-1); dom[0] = 0;
for (let moved = true; moved;) {
  moved = false;
  for (let i = post.length - 2; i >= 0; i--) {
    const v = post[i]; let d = -1;
    for (let p = indeg[v]; p < indeg[v + 1]; p++) { let a = preds[p]; if (dom[a] < 0) continue; if (d < 0) { d = a; continue; } let b = d; while (a !== b) { while (order[a] < order[b]) a = dom[a]; while (order[b] < order[a]) b = dom[b]; } d = a; }
    if (d !== dom[v]) { dom[v] = d; moved = true; }
  }
}
const kept = new Float64Array(count);
for (const v of post) { kept[v] += self(v); if (v) kept[dom[v]] += kept[v]; }
const MB = (b) => (b / 1048576).toFixed(1).padStart(7);
console.log(`heap ${MB(kept[0])} MB in ${post.length} objects`);
const by = new Map();
for (const v of post) { const t = types[n[v * N + F.type]], k = t === 'object' || t === 'native' ? name(v) : t; const g = by.get(k) ?? by.set(k, [0, 0]).get(k); g[0] += self(v); g[1]++; }
console.log('\nby kind, own size'); for (const [k, [b, c]] of [...by].sort((a, b) => b[1][0] - a[1][0]).slice(0, 25)) console.log(MB(b), String(c).padStart(8), k);
console.log('\nlargest holders, by what only they keep (each with the way to it)');
const path = (v) => { const p = []; for (let i = 0; i < 6 && v; i++) { const d = dom[v]; let l = '…'; for (let q = indeg[v]; q < indeg[v + 1]; q++) if (preds[q] === d) { l = label(via[q]); break; } p.unshift(`${l} <${name(v).slice(0, 40)}>`); v = d; } return p.join(' / '); };
// One that merely passes on one larger child is left out: the child says it.
const heavy = new Map(); for (const v of post) if (v) heavy.set(dom[v], Math.max(heavy.get(dom[v]) ?? 0, kept[v]));
for (const v of [...post].filter((v) => v && (heavy.get(v) ?? 0) < kept[v] * 0.8).sort((a, b) => kept[b] - kept[a]).slice(0, TOP)) console.log(MB(kept[v]), path(v));
if (since) {
  const old = load(since), had = new Set(); for (let i = F.id; i < old.nodes.length; i += N) had.add(old.nodes[i]);
  const kinds = new Map(), held = new Map(), add = (g, k, b) => { const x = g.get(k) ?? g.set(k, [0, 0]).get(k); x[0] += b; x[1]++; };
  // The way to a node by its dominators, places in a list and ids left out: a thousand alike are one row.
  const way = new Map(), wayTo = (v) => {
    const up = []; let w = v; for (; w && !way.has(w); w = dom[w]) up.push(w);
    for (let x = up.pop(); x !== undefined; x = up.pop()) { const d = dom[x]; let l = '…'; for (let q = indeg[x]; q < indeg[x + 1]; q++) if (preds[q] === d) { l = label(via[q]); break; } const t = `${String(l).replace(/^\[?\d+\]?$/, '[]').slice(0, 40)}<${str[n[x * N + F.name]].slice(0, 30)}>`, b = way.get(d) ?? []; way.set(x, b.at(-1) === t ? b : [...b, t].slice(-9)); }
    return (way.get(v) ?? []).join(' ');
  };
  for (const v of post) { if (!v || had.has(n[v * N + F.id])) continue; const t = types[n[v * N + F.type]]; add(kinds, t === 'object' || t === 'native' ? name(v) : t, self(v)); add(held, wayTo(dom[v] || v), self(v)); }
  const print = (g) => { for (const [k, [b, c]] of [...g].sort((x, y) => y[1][0] - x[1][0]).slice(0, TOP)) console.log(MB(b), String(c).padStart(8), k); };
  console.log(`\nnew since ${since.split('/').pop()}: ${MB([...kinds.values()].reduce((x, y) => x + y[0], 0))} MB\n\nby kind`); print(kinds); console.log('\nby what holds it'); print(held);
}
