// busy/play.mjs — performs a planned timetable (#10942) with ordinary client commands. Every Soul is a released client
// and every step a command an agent could send: a walk, a sit, an invitation, its accept. A step the world refuses is
// kept with its words and is not made to happen another way.
/** From how many seconds on a scene that begins after its time counts as late. */
export const LATE = 5;
const sleep = (ms) => new Promise((r) => setTimeout(r, Math.max(0, ms)));

/** Why an answer is not a yes: `{reason, detail, waitS}`, or null. */
export function refusal(a) {
  if (!a) return { reason: 'no-answer', detail: '' };
  const last = (a.receipt?.answers ?? []).findLast?.((x) => x.reason) ?? null;
  if (a.ok !== false && a.phase !== 'refused' && a.phase !== 'failed') return null;
  return { reason: last?.reason ?? a.reason ?? a.code ?? (a.raw !== undefined ? 'no-answer' : 'not-done'), detail: String(last?.detail ?? a.detail ?? a.why ?? a.raw ?? '').slice(0, 400), waitS: last?.step?.wait_s ?? null };
}

/**
 * play({plan, seats, now, log}) → {asked, refused, unheard, said, late}. `said`: each line and, where the world told its
 * speaker, whether the Soul it was for heard it. `late`: scenes that began more than LATE s after their
 * time, because a Soul of theirs was still in the one before. `seats[name].cli(...words)` is one client command; `now()` the
 * seconds since the timetable began. Every Soul has one lane: a scene begins for it when its time has come and the one
 * before has let it go.
 */
export async function play({ plan, seats, now, log = () => {}, pause = sleep }) {
  const refused = [], unheard = [], said = [], late = [], asked = {}, ids = new Map(), lanes = new Map(plan.cast.map((c) => [c.name, Promise.resolve()]));
  const until = (t) => pause((t - now()) * 1000);
  const mind = (name, scene) => {
    const say = async (...words) => {
      // a command that breaks (a full disk, a client that went) is a step that did not happen, never the end of the tool:
      // the rest is played, and whoever began the recording can stop what it started
      const at = now(), a = await Promise.resolve().then(() => seats[name].cli(...words.map(String))).catch((e) => ({ ok: false, reason: 'the command broke', detail: String(e?.message ?? e) })), no = refusal(a);
      asked[words[0]] = (asked[words[0]] ?? 0) + 1;
      if (no) refused.push({ at: Math.round(at * 10) / 10, who: name, scene: scene.id, asked: words.join(' ').slice(0, 160), reason: no.reason, detail: no.detail });
      return { a, no };
    };
    // asked again while the scene lasts: after the wait the world names, else a few seconds later
    const till = async (times, ...words) => {
      let r = await say(...words);
      for (let k = 1; r.no && k < times; k++) {
        const wait = r.no.waitS != null ? r.no.waitS + 1 : 3 + k * 2;
        if (now() + wait > scene.to - 5) break;
        await pause(wait * 1000);
        r = await say(...words);
      }
      return r;
    };
    const idOf = async (thing) => {
      if (/^[0-9a-f]{32}-\d+$/.test(thing)) return thing;
      if (!ids.has(thing)) {
        for (let k = 0; k < 3 && !ids.has(thing); k++) {
          const { a } = await say('find', thing, '--limit', '5'), hit = (a.found ?? []).filter((f) => f.name === thing).sort((p, q) => (p.metres ?? 1e9) - (q.metres ?? 1e9))[0]; // two of one name: the nearer
          if (hit) ids.set(thing, hit.id); else await pause(1500);
        }
        if (!ids.has(thing)) refused.push({ at: now(), who: name, scene: scene.id, asked: `find ${thing}`, reason: 'not-found', detail: '' });
      }
      return ids.get(thing) ?? null;
    };
    /** Words with `@thing` as the thing's id: null when one was not found. */
    const words = async (text) => {
      const out = [];
      for (const w of Array.isArray(text) ? text : text.split(' ')) {
        const m = /^(.*)@([a-z0-9-]+)$/i.exec(w), id = m ? await idOf(m[2]) : null;
        if (m && !id) return null;
        out.push(m ? m[1] + id : w);
      }
      return out;
    };
    const walk = (to, gait = 'walk', times = 2) => till(times, 'act', `walk:${to[0]},${to[1]}`, ...(gait === 'walk' ? [] : [`gait=${gait}`]), '--wait');
    return { name, say, till, words, idOf, walk };
  };

  /** Lines said in turn from now on, each by its Soul when it is there, spread over the scene. In a talk (`aloud to`)
   *  each names whom it is for: who spoke last, else who speaks next, of those who are there. */
  const lines = async (scene, minds, here, end) => {
    const every = Math.max(6, scene.every ?? 12);
    let i = 0;
    for (const [n, text] of scene.lines ?? []) {
      while (!here.has(n) && now() < end - 6) await pause(1000);
      if (now() > end - 4) break;
      const others = (scene.lines ?? []).map(([o]) => o), last = others.slice(0, i).findLast((o) => o !== n && here.has(o)) ?? others.slice(i + 1).find((o) => o !== n && here.has(o));
      if (here.has(n)) {
        const to = /^(sit|talk)$/.test(scene.play) ? last : undefined, r = await minds[n].say('say', text, ...(to ? ['--to', to] : []));
        said.push({ who: n, scene: scene.id, at: Math.round(now() * 10) / 10, ...(to ? { to, heard: r.a?.heard ?? null } : {}), ok: !r.no });
        if (to && r.a?.heard === false) unheard.push({ who: n, scene: scene.id, at: Math.round(now()), to, words: text });
      }
      await pause((every + ((i++ * 7) % 5) - 2) * 1000);
    }
  };

  const PLAY = {
    async sit(scene, minds) {
      const here = new Set(), talk = lines(scene, minds, here, scene.to);
      await Promise.all(scene.souls.map(async (s, i) => {
        const m = minds[s.name];
        await until(scene.from + s.go);
        const w = await m.words(`sit:@${scene.seats[i]}`);
        const r = w && await m.till(3, 'act', ...w, '--wait');
        if (r && !r.no) here.add(s.name);
        for (const act of (scene.acts?.[s.name] ?? [])) { const x = await m.words(act); if (x && now() < scene.to - 10) { await m.say('act', ...x, '--wait'); await pause(4000); } }
        await until(scene.to - s.stay);
        if (here.delete(s.name)) await m.till(2, 'act', 'rise', '--wait');
      }));
      await talk;
    },
    async talk(scene, minds) {
      const here = new Set(), talk = lines(scene, minds, here, scene.to);
      await Promise.all(scene.souls.map(async (s) => {
        await until(scene.from + s.go);
        if (!(await minds[s.name].walk(s.spot, s.gait)).no) here.add(s.name);
        await until(scene.to - s.stay);
      }));
      await talk;
    },
    async together(scene, minds) {
      const [first, ...rest] = scene.souls, lead = minds[first.name], here = new Set(), talk = lines(scene, minds, here, scene.to);
      let arrived = [];
      // one invitation to all of them; each accepts when it has come, so the activity grows while it goes on
      const asked = (async () => {
        await until(scene.from + first.go);
        if ((await lead.walk(first.spot, first.gait)).no) return false;
        if (scene.short) await Promise.race([Promise.all(arrived), until(scene.to - 8)]);
        if ((await lead.till(3, 'together', 'offer', scene.activity, ...rest.map((s) => s.name))).no) return false;
        here.add(first.name);
        return true;
      })();
      arrived = rest.map((s, i) => (async () => {
        await until(scene.from + (scene.joinAt ? scene.joinAt[i] : s.go));
        return !(await minds[s.name].walk(s.spot, s.gait)).no;
      })());
      await Promise.all(rest.map(async (s, i) => {
        const m = minds[s.name];
        if (!(await arrived[i]) || !(await asked)) return;
        await pause(1500 + i * 400);
        if ((await m.till(4, 'together', 'accept', scene.activity)).no) return;
        here.add(s.name);
        if (scene.short) return;
        await until(scene.to - s.stay);
        if (here.delete(s.name)) await m.say('together', 'leave', scene.activity);
      }));
      if (!scene.short && here.has(first.name)) { await until(scene.to - 0.5); here.delete(first.name); await lead.say('together', 'leave', scene.activity); }
      await talk;
    },
    async carry(scene, minds) {
      const load = plan.loads.find((l) => l.name === scene.load), crew = scene.souls.map((s) => minds[s.name]), lead = crew[0];
      await Promise.all(scene.souls.map(async (s, i) => {
        await until(scene.from + s.go);
        await crew[i].walk([load.at[0] + (i % 2 ? 1.4 : -1.4), load.at[1] + (i > 1 ? -1.3 : 1.2)], s.gait);
      }));
      const thing = await lead.idOf(scene.load);
      if (!thing) return;
      let id = null; const joined = new Set([lead.name]);
      try {
        const grips = ['front', 'back', 'left', 'right'];
        for (const [i, m] of crew.entries()) if ((await m.till(3, 'carry', 'grip', thing, grips[i])).no && i < 2) return;
        for (const m of crew.slice(1)) {
          const o = await lead.till(3, 'carry', 'offer', m.name); if (o.no) return;
          id ??= o.a.crew ?? null;
          for (let k = 0; k < 8; k++) { const r = await m.say('carry', 'accept'); if (!r.no) { joined.add(m.name); id ??= r.a.crew ?? null; break; } await pause(800); }
        }
        if (!id || (await lead.till(3, 'carry', 'lift', id, thing)).no) return;
        for (const to of [scene.bring, ...(scene.then ?? [])]) if (now() < scene.to - 12) await lead.till(2, 'carry', 'to', id, `${to[0]},${to[1]}`);
        await lead.till(3, 'carry', 'set-down', id);
      } finally { if (id) for (const m of crew) if (joined.has(m.name)) await m.say('carry', 'leave', id); }
    },
    async ride(scene, minds) {
      const here = new Set(), talk = lines(scene, minds, here, scene.to);
      await Promise.all(scene.souls.map(async (s) => {
        const m = minds[s.name];
        await until(scene.from + s.go);
        await m.walk(s.spot, s.gait);
        const w = await m.words(`${scene.verb ?? 'ride'}:@${scene.thing}`);
        if (w && !(await m.till(8, 'act', ...w, '--wait')).no) here.add(s.name);
        await until(scene.to - 1);
      }));
      await talk;
    },
    async solo(scene, minds) {
      const s = scene.souls[0], m = minds[s.name];
      await until(scene.from + s.go);
      if (s.spot) await m.walk(s.spot, s.gait);
      const rest = scene.rest ?? 6;
      for (let i = 0; now() < scene.to - 12; i++) {
        if (i >= scene.acts.length && !scene.again) break;
        const act = scene.acts[i % scene.acts.length], w = await m.words(act);
        if (!w) { await pause(3000); continue; }
        await (/^(say|carry|converse|give)$/.test(w[0]) ? m.say(...w) : m.till(2, 'act', ...w, '--wait'));
        await pause(Math.min(rest, scene.to - s.stay - now()) * 1000);
      }
      await until(scene.to - s.stay);
      if (scene.end) { const w = await m.words(scene.end); if (w) await m.say('act', ...w, '--wait'); }
    },
    async move(scene, minds) {
      await Promise.all(scene.souls.map(async (s, k) => {
        const m = minds[s.name];
        await until(scene.from + s.go);
        for (let i = 0; now() < scene.to - 8; i++) {
          if (i >= scene.path.length && !scene.again) break;
          const [x, z] = scene.path[i % scene.path.length];
          await m.walk([x + k * 0.9, z + k * 0.7], scene.gait ?? s.gait);
          if (scene.rest) await pause(scene.rest * 1000);
        }
        await until(scene.to - s.stay);
      }));
    },
  };

  for (const s of plan.scenes) {
    const free = s.souls.map((x) => lanes.get(x.name)), minds = Object.fromEntries(s.souls.map((x) => [x.name, mind(x.name, s)]));
    const done = Promise.all(free).then(() => until(s.from)).then(async () => {
      const after = Math.round((now() - s.from) * 10) / 10;
      if (after > LATE) late.push({ scene: s.id, seconds: after });
      log(`${s.id}: ${s.who.join(', ')}${after > LATE ? `, ${after} s late` : ''}`);
      try { await PLAY[s.play](s, minds); } catch (e) { refused.push({ at: now(), who: s.who[0], scene: s.id, asked: s.play, reason: 'the tool stopped', detail: String(e.stack ?? e).slice(0, 400) }); }
    });
    for (const x of s.souls) lanes.set(x.name, done);
  }
  await Promise.all(lanes.values());
  return { asked, refused, unheard, said, late };
}
