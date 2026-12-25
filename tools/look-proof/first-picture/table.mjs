// The profile of one visit as a table: for each stretch its own time on the page's processor, in half seconds. Pure, tested without a browser (first-table.test.mjs).
import { SourceMap } from 'node:module';
/** Innermost first: the first rule that fits a function on the stack, from the top of it down, names the stretch. */
export const STRETCHES = [
  ['shaders', /getProgramInfoLog|getShaderInfoLog|getProgramParameter|linkProgram|compileShader|WebGLProgram|WebGLPrograms|unhurried/], ['pictures and shapes to the card', /texImage|texSubImage|bufferData|bufferSubData|generateMipmap|texture-budget|WebGLTextures|WebGLAttributes/],
  ['clay', /look\/ceramic\/|groups\/ceramic/], ['far land', /ground\/(skyline|far-shapes|far-desk|massif)/], ['ground: what the page knows of it', /ground\/notes/], ['ground: stones and sand', /ground\/(stones|strewn|drift|rock|rock-foot|still|dusty)/], ['ground: pictures from above', /ground\/(map|detail|surface)|groups\/ground/],
  ['plants', /look\/(growth\/|grown-plants|plant-)/], ['hall: inside or outside', /shell-mask/], ['hall: bounced light', /hall-light|ground-light|groups\/bounce/], ['light of the lamps', /light-volume|groups\/volume|volume-fade/], ['mirrors', /inside-mirror|groups\/reflections/], ['panes', /look\/(pane-|glass|as-page)|groups\/glass/], ['sky and its light', /look\/(sky|environment)|groups\/(sky|environment)|PMREM/], ['shadows', /look\/(still-|sun-|body-shadows)|SunShadowCache|WebGLShadowMap/], ['levels of detail', /detail-levels|placed-files|shadow-parts/], ['the rest of the look', /rendering\/look\//],
  ['files read and unpacked', /GLTFLoader|DRACOLoader|meshopt|gltf-assets|asset-fetch|static-merge|shadow-proxy|fast-geometry|placed-models/], ['copies merged', /StaticBatch|InstanceOrder|EntityInstancer|instanc/i], ['the world built', /gen-mesh\/|WorldEntityLayer|world-compiler|v2-engine|replica|cborg/], ['people', /mars\/viewer|humanoid|body-model|floater/i], ['a picture drawn', /WebGLRenderer|three\.(core|module)|three\/src/], ['the page around it', /react|\.tsx/],
];
export function namer(mapOf) {
  const maps = new Map(), known = new Map();
  return (c) => { const key = `${c.url}:${c.lineNumber}:${c.columnNumber}:${c.functionName}`, had = known.get(key); if (had !== undefined) return had; const f = c.url.split('/').pop().split('?')[0]; let name = c.functionName;
    if (f) { if (!maps.has(f)) { const m = mapOf(f); maps.set(f, m ? new SourceMap(m) : null); } const e = maps.get(f)?.findEntry(c.lineNumber, c.columnNumber); name = e?.originalSource ? `${e.originalSource}:${e.originalLine + 1} ${c.functionName}` : `${f} ${c.functionName}`; } known.set(key, name); return name; };
}
/** `profile` as the browser gives it, times in ms from its start; `step`: ms of a column. */
export function table(profile, name, step = 500) {
  const nodes = new Map(profile.nodes.map((n) => [n.id, n])), up = new Map(), of = new Map(), rows = new Map(), own = new Map(); for (const n of profile.nodes) for (const c of n.children ?? []) up.set(c, n.id);
  const stretch = (id) => { const had = of.get(id); if (had) return had; let s = null; const top = nodes.get(id).callFrame.functionName; if (top === '(idle)') s = 'nothing to do'; else if (top === '(garbage collector)') s = 'memory tidied';
    for (let k = id; !s && k !== undefined; k = up.get(k)) { const n = name(nodes.get(k).callFrame); s = STRETCHES.find(([, r]) => r.test(n))?.[0] ?? null; } if (!s) s = top === '(program)' ? 'the browser itself' : 'other script'; of.set(id, s); return s; };
  let t = 0; profile.samples.forEach((id, i) => { const ms = (profile.timeDeltas[i] ?? 0) / 1000; t += ms; const s = stretch(id), k = Math.max(0, Math.floor(t / step)), row = rows.get(s) ?? []; row[k] = (row[k] ?? 0) + ms; rows.set(s, row); const n = name(nodes.get(id).callFrame), o = own.get(s) ?? new Map(); o.set(n, (o.get(n) ?? 0) + ms); own.set(s, o); });
  const sum = (r) => r.reduce((a, b) => a + (b ?? 0), 0);
  return [...rows].map(([s, r]) => ({ stretch: s, ms: Math.round(sum(r)), from: r.findIndex((x) => x > 1) * step, by: Array.from(r, (x) => Math.round(x ?? 0)), most: [...own.get(s)].sort((a, b) => b[1] - a[1]).slice(0, 4).map(([n, ms]) => `${Math.round(ms)} ${n.split('/').slice(-2).join('/')}`) })).sort((a, b) => b.ms - a.ms);
}
/** Until `end`, ms from the page's start: `offset` is what the profile began before it. */
export const until = (rows, end, offset = 0, step = 500) => rows.map((r) => ({ ...r, ms: r.by.slice(0, Math.ceil((end + offset) / step)).reduce((a, b) => a + b, 0) })).filter((r) => r.ms > 5).sort((a, b) => b.ms - a.ms);
/** For each function its time with all it calls, ms; a function that calls itself counts once. */
export function inclusive(profile, name) {
  const nodes = new Map(profile.nodes.map((n) => [n.id, n])), up = new Map(), self = new Map(), all = new Map(); for (const n of profile.nodes) for (const c of n.children ?? []) up.set(c, n.id);
  profile.samples.forEach((id, i) => self.set(id, (self.get(id) ?? 0) + (profile.timeDeltas[i] ?? 0) / 1000));
  for (const [id, ms] of self) { const seen = new Set(); for (let k = id; k !== undefined; k = up.get(k)) { const n = name(nodes.get(k).callFrame); if (!seen.has(n)) { seen.add(n); all.set(n, (all.get(n) ?? 0) + ms); } } }
  return all;
}
/** How often each function ran (the browser's own count), under the same names. `text`: a script's source by its address. */
export function counted(result, name, text) {
  const out = new Map(); for (const s of result) { const src = text(s.url); if (!src) continue; const lines = [0]; for (let i = src.indexOf('\n'); i >= 0; i = src.indexOf('\n', i + 1)) lines.push(i + 1);
    for (const f of s.functions) { const r = f.ranges[0]; if (!r?.count) continue; const open = src.indexOf('(', r.startOffset), at = open >= 0 && open < r.endOffset ? open : r.startOffset; let lo = 0, hi = lines.length - 1; while (lo < hi) { const m = (lo + hi + 1) >> 1; if (lines[m] <= at) lo = m; else hi = m - 1; } const n = name({ url: s.url, functionName: f.functionName, lineNumber: lo, columnNumber: at - lines[lo] }); out.set(n, (out.get(n) ?? 0) + r.count); } }
  return out;
}
