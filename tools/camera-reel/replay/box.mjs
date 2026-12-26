// camera-reel/replay/box.mjs: the page's own Broadcast over a recording, with no browser and no picture. It runs the page's
// WorldBroadcast, WorldDirector, stage, sequences, stories, planner and space map as they are in this checkout; what they
// ask of the page (this frame's bodies, who speaks, the stream) is given to them from the recording, at the page's pace:
//
// - `fps` even frames a second, or a page's own (`frames`: `[{ t, tick }]`, and when each part
//   reached it, `arrived`: `[{ t, to }]`; page.mjs keeps both); the page's clock is this clock, so nothing here depends on
//   the machine's speed;
// - the picture's bodies at the picture's time; the world's facts AHEAD_S before it at most, a half-second part at a time, so
//   0.6 to 1.1 s early, as on the page (v2-engine/bridge.ts PLAY_DELAY and BEHIND_US);
// - a line is "speaking" from the moment the picture reaches it (DialogueDock.tsx), its thread by the page's own dialogue-threads.ts.
//
// What it cannot judge is in README.md: above all framing. The planner sees the world's solids, never the drawn scene.
import { basename } from 'node:path';
import { browser, clockAt, pageAt, realNow } from './env.mjs';
browser();
const { WorldBroadcast, openGroundScene } = await import('../../../apps/web/src/WorldBroadcast.ts');
const { watchCameraStream } = await import('../../../apps/web/src/camera/stream-tap.ts');
const { speakingNow, speakNow } = await import('../../../apps/web/src/dialogue-speaking.ts');
const { createDialogueStore, ingestDialogue } = await import('../../../apps/web/src/dialogue-threads.ts');
const { earshotOf, hearersOf, speechOf } = await import('../../../apps/web/src/v2-engine/take-speech.ts');
const { recordedCarriers, carrierPoses } = await import('../../../apps/web/src/ride-carriers.ts');
const { soulIdOf } = await import('../../../apps/web/src/v2-engine/bridge.ts');
const { sampleTake } = await import('../../../mars/viewer/engine/take/replay.ts');
const { groundPoses } = await import('../../../mars/viewer/app/engine-view/recorded-body.ts');
await import('../../../apps/web/src/camera/broadcast-events.ts'); // (the page loads it when first asked: here it is there at once)

export const TICK_US = 50_000, AHEAD_S = 1.1, SPOKEN_RATE = 15;
/** The page's clock when Broadcast starts (ms since the page opened): any time after its first seconds. */
const OPEN_MS = 20_000;

/** A recording made ready to be shown many times: its bodies at every tick, who is who, and the lines said. */
export class Shown {
  constructor(rec) {
    this.rec = rec; this.fromS = rec.fromUs / 1e6;
    this.first = rec.chunks[0].fromTick; this.last = rec.chunks.at(-1).toTick;
    this.at = new Map(); this.k = 0;
    this.soulOf = new Map();
    for (const n of [...rec.first.nodes, ...rec.parts.flatMap((p) => p.nodes)]) if (n.soul) this.soulOf.set(n.id, soulIdOf(n.soul));
    const played = new Set(this.soulOf.values());
    this.entityOf = new Map(); // (a body nobody plays has a made-up Soul id in the page's records: it is not one)
    for (const r of rec.records) for (const [id, e] of Object.entries(r.records)) if (played.has(e.human?.soul)) this.entityOf.set(e.human.soul, id);
    this.bodyEntity = new Map([...this.soulOf].flatMap(([n, s]) => this.entityOf.has(s) ? [[n, this.entityOf.get(s)]] : []));
    this.lines = rec.told.filter((e) => e.t === 'said').sort((a, b) => a.at - b.at);
    this.extent = extentOf(rec);
    if (this.lines.length && !this.bodyEntity.size) throw new Error('somebody speaks and no body drawn is known to be a Soul\'s: the world\'s ids and the page\'s do not meet');
  }
  recordsAt(tick) { const r = this.rec.records; let i = r.length - 1; while (i > 0 && r[i].tick > tick) i--; return r[i].records; }
  /** The bodies drawn at `tick` (a part of one is a frame between two), as LiveWorld hands them on. */
  frame(tick) {
    let f = this.at.get(tick);
    if (f) return f;
    const c = this.rec.chunks;
    let i = Math.min(c.length - 1, Math.max(0, Math.floor((tick - this.first) / (c[0].toTick - c[0].fromTick))));
    while (i > 0 && c[i].fromTick > tick) i--;
    while (i < c.length - 1 && c[i].toTick <= tick) i++;
    const records = this.recordsAt(tick), entities = groundPoses(sampleTake(c[i].take, (tick - c[i].take.startTick) * c[i].take.dt).entities, records);
    f = { entities, records, chunk: i };
    if (Number.isInteger(tick)) this.at.set(tick, f);
    return f;
  }
}

/** The open ground's rectangle (LiveWorld: `entityLayer.groundExtent()`), from the world's ground tiles, else round its bodies. */
function extentOf(rec) {
  let x0 = Infinity, z0 = Infinity, x1 = -Infinity, z1 = -Infinity;
  for (const c of rec.chunks.filter((_, i) => i % 30 === 0)) for (const t of Object.values(c.take.tracks)) if (t.length) { const [, x, , z] = t[0]; x0 = Math.min(x0, x / 1000); x1 = Math.max(x1, x / 1000); z0 = Math.min(z0, z / 1000); z1 = Math.max(z1, z / 1000); }
  return Number.isFinite(x0) ? [Math.min(-256, x0 - 60), Math.min(-256, z0 - 60), Math.max(256, x1 + 60), Math.max(256, z1 + 60)] : [-256, -256, 256, 256];
}

/** The world as the stream has it at `us`: a snapshot, and the place in `parts` it is up to. */
export function stateAt(rec, us) {
  const nodes = new Map(rec.first.nodes.map((n) => [n.id, n])); let i = 0;
  for (; i < rec.parts.length && rec.parts[i].to <= us; i++) { const p = rec.parts[i]; for (const id of p.removed) nodes.delete(id); for (const n of p.nodes) nodes.set(n.id, n); }
  const all = new Set([...rec.first.nodes, ...rec.parts.flatMap((p) => p.nodes)].map((n) => n.id));
  return { nodes: [...nodes.values()], removed: [...all].filter((id) => !nodes.has(id)), next: i };
}

const turn = () => new Promise((ok) => setImmediate(ok));

/** One viewing: Broadcast opened at `openS` seconds into the recording with `seed`, for `seconds`. `search`: the page's switches. `views`: a world's town views.
 *  → `{ shots, framings, views, frames, ms }`; `views`: when the camera had a new one (`Lens`); `framings`: each row of the page's rundown, `{ t, key, souls, cut }`; a shot: `{ from, to (s from the opening), key, label, subject, souls, sort, scale, beats, why, cut }`. */
export async function run(shown, { seed, search = '', openS = 0, seconds = Infinity, fps = 20, frames: drawn = null, arrived = null, openMs = OPEN_MS, daylight = .8, views = [], mine = [], eden = false, aspect = 16 / 9, onFrame = null, onOpen = null } = {}) {
  const { rec } = shown, t0 = realNow(), epoch = rec.fromUs / 1000 + openS * 1000 - openMs;
  const least = Math.max(shown.first, Math.ceil(rec.fromUs / TICK_US)), openTick = drawn?.[0].tick ?? least + Math.round(openS * 1e6 / TICK_US);
  // how far the stream has told the world by `t`: a page's own arrivals, else a half-second part at a time, AHEAD_S before the picture
  let heard = -1; const told = (t, us) => { if (!arrived) return us + AHEAD_S * 1e6; while (heard + 1 < arrived.length && arrived[heard + 1].t <= t) heard++; return heard < 0 ? us : arrived[heard].to; };
  pageAt(search, '/w/' + (rec.name || 'recording'));
  globalThis.__soulsRundown = []; globalThis.__soulsBroadcastCuts = []; globalThis.__soulsBroadcastLog = [];
  clockAt(openMs, epoch);
  speakingNow.clear();
  const store = createDialogueStore(), reader = watchCameraStream(new EventTarget()), send = (data) => reader.dispatchEvent(new MessageEvent('message', { data }));
  const start = stateAt(rec, told(0, openTick * TICK_US));
  send({ t: 'snapshot', s: { nodes: start.nodes, removed: start.removed } });
  let part = start.next, line = shown.lines.findIndex((l) => l.at > openTick * TICK_US); if (line < 0) line = shown.lines.length;
  const b = new WorldBroadcast({}, seed), scene = openGroundScene(shown.extent), minds = new Set(mine);
  let frame, records, tick = openTick, carriers = [], chunks = [];
  b.hints = () => ({ chunks, past: false, soulEntity: (s) => { const id = shown.entityOf.get(s); return id && frame[id] ? id : null; }, mine: () => [...minds].map((s) => shown.entityOf.get(s)).filter(Boolean), eden, daylight, carriers, ...(eden ? {} : { views }) });
  for (let i = 0; i < 400 && !(b.stage && b.viewsModule); i++) await turn();
  if (!b.stage) throw new Error('the page\'s camera planner did not load: ' + JSON.stringify(globalThis.__soulsBroadcastLog));
  onOpen?.(b);
  const rows = [], lens = new Lens(); let row = null, frames = 0, spoken = 0, carrierRecords = null, carrierIds = [];
  const end = Math.min(shown.last - 1, openTick + seconds * 1e6 / TICK_US); let before = null;
  for (;; frames++) {
    if (drawn && frames >= drawn.length) break;
    const t = drawn ? drawn[frames].t : frames / fps;
    tick = drawn ? drawn[frames].tick : openTick + t * 1e6 / TICK_US;
    if (tick > end) break;
    const us = tick * TICK_US, known = told(t, us), step = before === null ? 1 / fps : t - before;
    before = t;
    clockAt(openMs + t * 1000, epoch);
    // what the stream has brought by now
    while (part < rec.parts.length && rec.parts[part].to <= known) send({ t: 'part', p: rec.parts[part++] });
    const f = shown.frame(tick); frame = f.entities; records = f.records;
    // the lines the picture has come to
    for (; line < shown.lines.length && shown.lines[line].at <= us; line++) {
      const l = shown.lines[line], soul = shown.soulOf.get(l.body), id = soul && shown.entityOf.get(soul);
      if (!id || !frame[id]) continue;
      const mm = (e) => e ? e.p.map((v) => v * 1000) : null, others = [...shown.entityOf].filter(([s]) => s !== soul).map(([s, e]) => ({ soul: s, p: mm(frame[e]) }));
      const at = Date.now(), text = '.'.repeat(Math.max(1, Math.round(l.length / 1e6 * SPOKEN_RATE)));
      const m = speechOf({ id: line, tick: Math.floor(l.at / TICK_US), at, from: soul, to: '', fromName: soul, toName: '', act: 'say', text, place: null }, l.reach, hearersOf(mm(frame[id]), earshotOf(l.reach) * 1000, others));
      ingestDialogue(store, [m], [], at);
      const th = [...store.threads.values()].find((x) => x.lines.some((y) => y.key === 'sp:' + m.id));
      if (th) spoken++;
      if (th) speakNow(soul, { colour: th.colour, since: performance.now(), thread: th.id, text, private: false, key: 'sp:' + m.id });
    }
    if (records !== carrierRecords) { carrierRecords = records; carrierIds = recordedCarriers(records); }
    carriers = carrierIds.length ? carrierPoses(carrierIds, frame) : [];
    // the chunks the page has: up to AHEAD_S from the picture, cut off there
    const have = Math.floor(known / 500_000) * 500_000 / TICK_US;
    chunks = rec.chunks.slice(Math.max(0, f.chunk - 1), f.chunk + 3).filter((c) => c.fromTick < have).map((c) => c.toTick <= have ? c : { ...c, toTick: have });
    const shot = b.sample(frame, records, scene, tick, .05, aspect, performance.now() / 1000, step, []);
    if (frames < 40) await turn(); // (what the page loads when first asked)
    const r = globalThis.__soulsRundown.at(-1), c = b.choice;
    if (r && r !== row?.r) { row = { r, t, key: c?.key ?? r.key, label: c?.label ?? '', subject: c?.kind === 'subjects' ? r.souls[0] ?? c.focus : null, path: b.framing?.path ?? 'view', why: c?.why ?? r.why }; rows.push(row); }
    if (row) row.end = t + step;
    if (shot?.pose) { const who = r?.souls[0] ?? null; lens.see(t, shot.pose, frame[who]?.p ?? null, who, !!row && row.t === t && !!r.cut); }
    onFrame?.({ t, tick, broadcast: b, shot, frame });
  }
  clockAt(null);
  return { seed, search, openS, shots: shotsOf(rows), framings: rows.map(({ t, r }) => ({ t, key: r.key, souls: [...r.souls], cut: !!r.cut })), log: globalThis.__soulsBroadcastLog.slice(), frames, spoken, views: lens.views, ms: Math.round(realNow() - t0) };
}

/** When the camera itself has a new view: a cut, another Soul in front, or since the last new view 30 degrees round that Soul or 1.6 times its size. (The shot list
 *  does not tell when the camera wanders within a framing.) */
export class Lens {
  views = []; last = null;
  see(t, { position, target, fov }, body, who, cut) {
    const from = (at) => { const d = position.map((x, i) => x - at[i]), far = Math.hypot(...d) || 1e-6; return { dir: d.map((x) => x / far), size: far * Math.tan(fov * Math.PI / 360) }; }, l = this.last, at = body ?? target;
    const same = ({ dir, size }) => dir[0] * l.dir[0] + dir[1] * l.dir[1] + dir[2] * l.dir[2] > Math.cos(Math.PI / 6) && size < 1.6 * l.size && l.size < 1.6 * size;
    if (l && !cut && l.who === who && (same(from(at)) || same(from(l.at)))) return; // (against where the Soul stood then: it alone has moved, not the camera)
    this.last = { ...from(at), who, at: [...at] };
    if (!cut && this.views.length && t - this.views.at(-1) < 2) return; // (a glide under way belongs to the view it goes to)
    this.views.push(+t.toFixed(2));
  }
}

/** The framings of the page's rundown as shots: one from cut to cut. A framing glided to stays in its shot, but for a new choice. */
export function shotsOf(rows) {
  const out = [];
  for (const x of rows) {
    const last = out.at(-1), { r } = x, beat = { at: +x.t.toFixed(2), beat: r.beat ?? r.why, scale: r.scale, move: r.move, souls: [...r.souls] };
    if (last && !r.cut && last.key === x.key) { last.to = x.end; last.beats.push(beat); for (const s of r.souls) if (!last.souls.includes(s)) last.souls.push(s); continue; }
    out.push({ from: x.t, to: x.end, key: x.key, label: x.label, subject: x.subject, souls: [...r.souls], sort: x.path, scale: r.scale, beats: [beat], why: x.why, tier: r.tier, cut: r.cut, ...(r.mine ? { mine: true } : {}) });
  }
  return out.map((s) => ({ ...s, from: +s.from.toFixed(2), to: +s.to.toFixed(2) }));
}

export const DIRECTORS = { today: '', stories: 'director=stories', newsroom: 'director=newsroom', rota: 'director=rota', plain: 'director=plain' };
export const nameOf = (file) => basename(file).replace(/\.[^.]*$/, '');
