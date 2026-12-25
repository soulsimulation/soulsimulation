import { WORLDS, said } from './map-load.mts';
import { SpaceMap, tileKey } from './space-map/space-map.ts';
import { SpaceWorkerState } from './space-map/space-map.worker.ts';
import { FollowPlanner } from './planner/planner.ts';
import { ViewRoses } from './space-map/rose.ts';
import { OwnSpace } from './rides.ts';
import { Interior } from './interior.ts';
import { drawTile } from './space-map/build.ts';
import { createHash } from 'node:crypto';
const A = ['ground', 'bottom', 'top', 'flags', 'room'] as const;
for (const w of WORLDS) { let msgs: any[]; try { msgs = said(w); } catch (e) { console.log(w, 'missing'); continue; }
  const st = new SpaceWorkerState(), map = new SpaceMap(); let ms = 0; for (const m of msgs) { const t = performance.now(), u = st.receive(m); ms += performance.now() - t; if (u) map.apply(u); }
  const b = (st.builder as any), tiles = [...map.tiles.values()], C = 4096, flat: Record<string, number> = {}, kinds: Record<string, number> = {}, seen = new Map<string, number>(); let dup = 0, own = 0, x0 = 1e9, x1 = -1e9, z0 = 1e9, z1 = -1e9, none = 0, saved = 0, dupArr = 0, waterShared = 0; const arrSeen = new Set<string>(), buffers = new Set<ArrayBufferLike>();
  for (const t of tiles) { if (buffers.has(t.ground.buffer)) { waterShared++; continue; } buffers.add(t.ground.buffer); own++;
    const its = [...b.byTile.get(tileKey(t.tx, t.tz))].flatMap((o: string) => b.owners.get(o).items), ks = [...new Set(its.map((i: any) => i.t + (i.soft ? '-soft' : '')))].sort().join('+'); kinds[ks] = (kinds[ks] ?? 0) + 1;
    x0 = Math.min(x0, t.tx); x1 = Math.max(x1, t.tx + 1); z0 = Math.min(z0, t.tz); z1 = Math.max(z1, t.tz + 1);
    let any = false; for (let k = 0; k < C && !any; k++) any = t.bottom[k] <= t.top[k] || t.room[k] !== 0 || t.flags[k] !== 0; if (!any) none++;
    const whole = createHash('md5'); for (const a of A) { const v = t[a] as any; let same = true; for (let k = 1; k < C && same; k++) same = v[k] === v[0]; if (same) { flat[a] = (flat[a] ?? 0) + 1; saved += v.byteLength; } const h = createHash('md5').update(a).update(new Uint8Array(v.buffer, v.byteOffset, v.byteLength)).digest('hex'); if (arrSeen.has(h)) dupArr += v.byteLength; arrSeen.add(h); whole.update(h); } const h = whole.digest('hex'); if (seen.has(h)) dup++; seen.set(h, 1); }
  console.log(`\n${w}: messages ${msgs.length}, tiles ${tiles.length} (${own} own, ${waterShared} on shared water), ${(map.bytes() / 1e6).toFixed(1)} MB, extent ${(x1 - x0) * 32} x ${(z1 - z0) * 32} m, drawn in ${ms.toFixed(0)} ms, ${(ms / tiles.length).toFixed(3)} ms each; terrain ${map.terrain?.tiles.size ?? 0} tiles`);
  console.log('  what reaches the tiles', Object.entries(kinds).sort((a, b) => b[1] - a[1]).slice(0, 8)); console.log('  nothing standing', none, ' equal to another', dup, ' one value throughout', flat, ` saved by sharing one-value arrays ${(saved / 1e6).toFixed(1)} MB, by sharing every equal array ${(dupArr / 1e6).toFixed(1)} MB`);
  const by = new Map<string, number>(); for (const [o, r] of b.owners) { const k = (st.nodes.get(o)?.kind ?? o).split('@')[0]; by.set(k, (by.get(k) ?? 0) + r.tiles.size); } console.log('  widest', [...b.owners].map(([o, r]: any) => [(st.nodes.get(o)?.kind ?? o).split('@')[0], r.tiles.size, r.items.length]).sort((a: any, b: any) => b[1] - a[1]).slice(0, 6)); console.log('  by kind', [...by].sort((a, b) => b[1] - a[1]).slice(0, 8));
  // a minute's following: a walk through the built middle, 1.4 m/s, at 30 frames a second, on ground
  const asked = new Set<number>(), get = map.tiles.get.bind(map.tiles); map.tiles.get = (k: number) => { asked.add(k); return get(k); };
  const mids = tiles.filter((t) => { let n = 0; for (let k = 0; k < C; k += 7) if (t.bottom[k] <= t.top[k]) n++; return n > 40; }), at = mids.length ? [mids[mids.length >> 1].tx * 32 + 16, mids[mids.length >> 1].tz * 32 + 16] : [0, 0];
  const roses = new ViewRoses(map), space = new OwnSpace(map as any, roses), planner = new FollowPlanner(space as any, undefined as any, new Interior(map as any)); let view: any = { eye: [at[0] - 6, map.groundAt(at[0], at[1]) + 4, at[1] + 6], look: [at[0], map.groundAt(at[0], at[1]) + 1, at[1]], fov: 45, aspect: 16 / 9 };
  const walk = (t: number) => { const d = t * 1.4 % 80, x = at[0] + (d < 20 ? d : d < 40 ? 20 : d < 60 ? 60 - d : 0), z = at[1] + (d < 20 ? 0 : d < 40 ? d - 20 : d < 60 ? 20 : 80 - d); return [x, map.groundAt(x, z), z]; }, times: number[] = [];
  try { for (let i = 0; i < 1800; i++) { const t = i / 30, f: number[] = []; for (let s = 0.1; s <= 1.001; s += 0.1) f.push(s, ...walk(t + s)); const q = performance.now(), p = planner.update(t, 1 / 30, { kind: 'soul', members: [{ id: 'a', p: walk(t), future: f, facing: 0 }] } as any, view); times.push(performance.now() - q); view = { ...view, eye: p.eye, look: p.look }; } } catch (e) { console.log('  planner', String(e).slice(0, 200)); }
  const have = [...asked].filter((k) => map.tiles.has(k)).length; let far = 0; for (const k of asked) { const tx = Math.floor(k / 16384) - 8192, tz = (k % 16384) - 8192; far = Math.max(far, Math.hypot(tx * 32 + 16 - at[0], tz * 32 + 16 - at[1])); } times.sort((a, b) => a - b);
  console.log(`  a minute's following: asks ${asked.size} tiles, ${have} that are drawn, farthest ${far.toFixed(0)} m; the planner ${times[900]?.toFixed(3)} ms a frame, worst ${times.at(-1)?.toFixed(1)}`);
  // one tile alone
  const each: number[] = []; for (const t of tiles.slice(0, 1500)) { const its = [...b.byTile.get(tileKey(t.tx, t.tz))].flatMap((o: string) => b.owners.get(o).items), q = performance.now(); drawTile(t.tx, t.tz, its, st.builder.terrain, (id) => b.roomIx.get(id) ?? 0, b.rooms); each.push(performance.now() - q); } each.sort((a, b) => a - b); console.log(`  one tile: middle ${each[each.length >> 1].toFixed(3)} ms, 99 of 100 under ${each[Math.floor(each.length * .99)].toFixed(3)}, worst ${each.at(-1)!.toFixed(2)}`);
}
