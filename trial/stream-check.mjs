// TRIAL, never merged (#7794): four real clients build the bay and take it down, one join each time, and the public
// stream, read by the page's own worker, says where every part is. No browser.
import { rehearseLocal } from '../tools/playtest/rack-bay/site.mjs';
import { streamViewer, closeViewers, pageKey } from '../tools/playtest/observer/new-engine/stream.mjs';

const runs = Number(process.argv[2] ?? 1), say = o => console.log('CHECK ' + JSON.stringify(o));
let failed = 0;
for (let run = 1; run <= runs; run++) {
  let viewer, timer, stock, first, from, early = null;
  const seen = {}, seated = [], said = {};
  const at = n => n.pos.map(v => Number(v) / 1e6);  // µm in its parent, in metres
  const look = () => {
    if (!stock) return;
    const s = from ? Math.round((Date.now() - from) / 100) / 10 : null;
    let inPlace = 0;
    for (const [place, id] of Object.entries(stock)) {
      const n = viewer.nodes.get(pageKey(id));
      if (!n) { seen[place] ??= {}; seen[place].gone = s; continue; }
      if (n.slot !== null && n.slot !== undefined && n.parent === first.plan) inPlace++;
      else if (from) {
        seen[place] ??= {};
        seen[place].out ??= s;
        if (n.parent === first.ground) seen[place].ground = seen[place].ground ?? s; else { delete seen[place].ground; seen[place].held = true; }
      }
    }
    if (from && seated.at(-1)?.[1] !== inPlace) seated.push([s, inPlace]);
    const errs = viewer.errors?.length ?? 0;
    if (errs !== (said.errs ?? 0)) { said.errs = errs; say({ run, s, streamError: String(viewer.errors.at(-1)).slice(0, 300) }); }
  };
  const result = await rehearseLocal({ plan: 'mars:deck_single', takeDown: true, onError: e => console.error('FAILED', e.step ?? '', e.detail ?? '', String(e.stack ?? e).split('\n').slice(0, 3).join(' | ').replaceAll(process.cwd(), '.')),
    async onReady({ page, site }) {
      const answer = await fetch(page), stream = /"v2Stream"\s*:\s*"([^"]+)"/.exec(await answer.text())?.[1];
      if (!stream) throw Error('the page names no stream');
      viewer = await streamViewer({ stream: new URL(stream, answer.url).href });
      const ids = Object.values(site.stock).map(pageKey);
      await viewer.until(() => ids.every(id => viewer.nodes.has(id)), 60_000);
      const plan = pageKey(site.planId);
      first = { plan, ground: viewer.nodes.get(plan).parent, lay: Object.fromEntries(Object.entries(site.stock).map(([p, id]) => [p, at(viewer.nodes.get(pageKey(id)))])) };
      stock = site.stock;
      timer = setInterval(look, 100);
    },
    async onTakeDown() { look(); from = Date.now(); },
    // The rehearsal ends its own world after the last leave; what the reader meets from then on is that.
    async onDown() { look(); early = said.errs ?? 0; },
    // What the build says of itself, by every line that changes, and what each builder's own client sees once it has stood a while.
    async onLook({ d, seats }) {
      const s = Math.round((Date.now() - from) / 1000);
      const acts = d.nodes.filter(n => /_activity|carry|lift/.test(n.kind) || JSON.stringify(n).includes('member.'));
      const say1 = JSON.stringify(acts).slice(0, 2500);
      const bodies = d.nodes.filter(n => /body/.test(n.kind)).map(n => [n.id, n.parent, n.at]);
      const line = say1.replace(/[0-9.]+(?=,|\])/g, m => String(Math.round(Number(m) * 10) / 10));
      if (line !== said.line) { said.line = line; said.at = s; console.log(`LOOK ${s}s ${line}`); }
      if (s - (said.seen ?? 0) >= 20) {
        said.seen = s;
        console.log(`BODIES ${s}s ${JSON.stringify(bodies)}`);
        for (const [i, seat] of seats.entries()) { const got = await seat.cli('look').catch(e => String(e)); console.log(`SEAT ${i} ${s}s ${JSON.stringify(got).slice(0, 1800)}`); }
      }
    },
  }).catch(e => ({ ok: false, thrown: e.step ?? 'start' }));
  look();
  clearInterval(timer);
  const parts = stock && first ? Object.entries(stock).map(([place, id]) => {
    const n = viewer.nodes.get(pageKey(id)), was = first.lay[place];
    return { place, onGround: n?.parent === first.ground && (n.slot ?? null) === null, mm: n ? Math.round(1000 * Math.hypot(at(n)[0] - was[0], at(n)[2] - was[2])) : null, ...seen[place] };
  }) : [];
  const home = parts.filter(p => p.onGround && p.mm <= 1000 && p.held).length;
  say({ run, ok: result.ok, build_s: result.seconds, down: result.down, back: result.back, failed: result.failed ?? result.thrown, refusals: result.refusals, clientErrors: result.clientErrors });
  say({ run, stream: { parts: parts.length, home, streamErrors: early, afterItEnded: (viewer?.errors?.length ?? 0) - (early ?? 0), seated } });
  for (const p of parts) say({ run, ...p });
  if (!result.ok || home !== 13 || early !== 0) failed++;
}
closeViewers();
say({ runs, failed });
process.exit(failed ? 1 : 0);
