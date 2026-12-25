// What grew between two heap snapshots of one page: by kind, and by the thing that already stood in the first one and holds what is new.
//   node grew.mjs <first> <second>
import { readFileSync } from 'node:fs'; import { fileURLToPath } from 'node:url';
export function read(file) {
  const b = Buffer.isBuffer(file) ? file : readFileSync(file), meta = JSON.parse(b.subarray(b.indexOf('"meta":') + 7, end(b, b.indexOf('"meta":') + 7))), nums = (key, size) => { let i = b.indexOf(`"${key}":[`); i = b.indexOf(91, i) + 1; const out = new Float64Array(size); let k = 0, v = 0, on = false; for (;; i++) { const c = b[i]; if (c >= 48 && c <= 57) { v = v * 10 + c - 48; on = true; } else { if (on) { out[k++] = v; v = 0; on = false; } if (c === 93) break; } } return out.subarray(0, k); };
  const count = (key) => Number(new RegExp(`"${key}":(\\d+)`).exec(b.subarray(0, 20_000).toString())[1]);
  const nodes = nums('nodes', count('node_count') * meta.node_fields.length), edges = nums('edges', count('edge_count') * meta.edge_fields.length);
  const s = b.lastIndexOf('"strings":['), strings = JSON.parse(b.subarray(s + 10, b.lastIndexOf(93) + 1));
  const N = Object.fromEntries(meta.node_fields.map((f, i) => [f, i])), NF = meta.node_fields.length, EF = meta.edge_fields.length, types = meta.node_types[N.type], etypes = meta.edge_types[0], n = nodes.length / NF;
  const first = new Float64Array(n + 1); for (let i = 0, e = 0; i < n; i++) { first[i] = e; e += nodes[i * NF + N.edge_count]; first[i + 1] = e; }
  const type = (i) => types[nodes[i * NF + N.type]], name = (i) => strings[nodes[i * NF + N.name]] ?? '', id = (i) => nodes[i * NF + N.id], size = (i) => nodes[i * NF + N.self_size];
  const kind = (i) => { const t = type(i); return /string/.test(t) ? 'text' : t === 'code' ? 'code' : t === 'number' || t === 'heap number' ? 'number' : `${t} ${name(i).slice(0, 90)}`; };
  // the shortest way that holds each thing: from the page's window first, then from the engine's own roots
  const by = new Int32Array(n).fill(-1), how = new Int32Array(n).fill(-1), queue = new Int32Array(n); let head = 0, tail = 0;
  const push = (j, i, e) => { if (by[j] === -1 && j !== 0) { by[j] = i; how[j] = e; queue[tail++] = j; } };
  const walk = () => { while (head < tail) { const i = queue[head++]; for (let e = first[i]; e < first[i + 1]; e++) if (etypes[edges[e * EF]] !== 'weak') push(edges[e * EF + 2] / NF, i, e); } };
  for (let e = first[0]; e < first[1]; e++) { const j = edges[e * EF + 2] / NF; if (type(j) !== 'synthetic' && /^Window|global/i.test(name(j))) push(j, 0, e); } walk();
  for (let e = first[0]; e < first[1]; e++) push(edges[e * EF + 2] / NF, 0, e); walk();
  const edge = (e) => { const t = etypes[edges[e * EF]], v = edges[e * EF + 1]; return t === 'element' || t === 'hidden' ? '[*]' : `.${strings[v] ?? v}`.replace(/\d{3,}/g, '#'); };
  return { n, type, name, id, size, kind, by, how, edge };
}
function end(b, i) { let d = 0; for (let k = i; ; k++) { if (b[k] === 123) d++; else if (b[k] === 125 && --d === 0) return k + 1; } }
const add = (m, k, size, x) => { const r = m.get(k) ?? { n: 0, size: 0, x }; r.n++; r.size += size; m.set(k, r); };
export function compare(A, B) {
  const kinds = (S, sign, m) => { for (let i = 0; i < S.n; i++) { const k = S.kind(i), r = m.get(k) ?? { n: 0, size: 0 }; r.n += sign; r.size += sign * S.size(i); m.set(k, r); } return m; }, byKind = kinds(A, -1, kinds(B, 1, new Map()));
  const ids = (S) => { const s = new Set(); for (let i = 0; i < S.n; i++) s.add(S.id(i)); return s; }, inA = ids(A), inB = ids(B);
  // each new (or gone) thing counts for the nearest thing on its way that stands in both, and for the field that leads to it
  const held = (S, other) => { const m = new Map(), inside = new Map(); for (let i = 1; i < S.n; i++) { if (other.has(S.id(i))) continue; let j = i, e = -1; for (let hop = 0; j > 0 && hop < 1e6 && !other.has(S.id(j)); hop++) { e = S.how[j]; j = S.by[j]; } if (j < 0) { add(m, 'held by nothing', S.size(i), -1); continue; } const k = `${S.id(j)}${e < 0 ? '' : S.edge(e)}`; add(m, k, S.size(i), j); const t = inside.get(k) ?? new Map(); add(t, S.kind(i), S.size(i)); inside.set(k, t); } return { m, inside }; };
  const came = held(B, inA), gone = held(A, inB), net = []; for (const [k, r] of came.m) { const g = gone.m.get(k) ?? { n: 0, size: 0 }; net.push({ k, n: r.n - g.n, size: r.size - g.size, x: r.x, came: r.size, inside: came.inside.get(k) }); }
  const way = (S, i) => { const w = []; for (let k = 0; i > 0 && k < 60; k++) { w.push(`${S.kind(i).replace(/^(object|native|closure) /, '')}⟵${S.how[i] < 0 ? '' : S.edge(S.how[i])}`); i = S.by[i]; } return w.length > 16 ? [...w.slice(0, 11), `… ${w.length - 15} …`, ...w.slice(-4)] : w; };
  return { byKind: [...byKind].map(([k, r]) => ({ k, ...r })).sort((a, b) => b.size - a.size), net: net.sort((a, b) => b.size - a.size).map((r) => ({ ...r, way: r.x > 0 ? way(B, r.x) : [] })) };
}
if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [a, b] = process.argv.slice(2).map(read), sum = (S) => { let s = 0; for (let i = 0; i < S.n; i++) s += S.size(i); return s; }, KB = (x) => (x / 1024).toFixed(1).padStart(10) + ' KB';
  console.log(`first ${KB(sum(a))} in ${a.n} things, second ${KB(sum(b))} in ${b.n} things`); const r = compare(a, b);
  console.log('\n== grew most, by kind'); for (const x of r.byKind.slice(0, 45)) console.log(KB(x.size), String(x.n).padStart(8), x.k);
  console.log('\n== shrank most, by kind'); for (const x of r.byKind.slice(-12)) console.log(KB(x.size), String(x.n).padStart(8), x.k);
  console.log('\n== who holds what is new (new less gone; the holder stood in both)'); for (const x of r.net.slice(0, 40)) { console.log(KB(x.size), String(x.n).padStart(8), x.k, `(came ${KB(x.came).trim()})`); console.log('      way:', x.way.join(' ')); console.log('      inside:', [...x.inside].sort((p, q) => q[1].size - p[1].size).slice(0, 7).map(([k, v]) => `${k} ×${v.n} ${KB(v.size).trim()}`).join(' | ')); }
}
