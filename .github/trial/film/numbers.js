// TRIAL (#4932): read from the page itself at the moment it shows: where the thing driven and its rider are DRAWN, the
// rider's hands from the bar and its feet. Metres, the page's frame.
({ thing, rider, bar }) => {
  const w = window.__soulsEntity; if (!w) return { missing: 'no entity world' };
  const c = w.contactFrame(), layer = w.layer, at = (v) => v.map((x) => +x.toFixed(3));
  const bodies = Object.keys(c.bones ?? {}), body = bodies.find((k) => k === rider) ?? null;
  const e = body ? c.entities[body] : null, b = body ? c.bones[body] : null;
  const id = e?.state?.seatIn ?? thing, d = layer.drawn.get(id) ?? layer.drawn.get(thing);
  const out = { id, bodies: bodies.length, tick: c.tick, dt: c.dt, takeThing: c.entities[id] ? { p: at(c.entities[id].p), yaw: c.entities[id].yaw } : null };
  if (d) {
    d.obj.updateWorldMatrix(true, false);
    const m = d.obj.matrixWorld.elements;
    out.thing = { p: at([m[12], m[13], m[14]]), yaw: Math.atan2(m[8], m[10]) };
    if (b) {
      // the bar in the world, as drawn: from end to end; a hand's distance to the nearest point of it
      const on = (p) => [0, 1, 2].map((i) => m[i] * p[0] + m[4 + i] * p[1] + m[8 + i] * p[2] + m[12 + i]);
      const [p, q] = [on([-bar.half, bar.at[1], bar.at[2]]), on([bar.half, bar.at[1], bar.at[2]])];
      const far = (x) => { const u = q.map((v, i) => v - p[i]), t = Math.max(0, Math.min(1, u.reduce((s, v, i) => s + v * (x[i] - p[i]), 0) / u.reduce((s, v) => s + v * v, 0))); return Math.hypot(...x.map((v, i) => v - p[i] - t * u[i])); };
      out.hands = Object.fromEntries(b.arms.map((a) => [a.side, +(far(a.palm) * 1000).toFixed(0)]));
      // the feet in the thing's own frame (it is not scaled): across, up from its floor, ahead
      const inv = (x) => { const v = x.map((n, i) => n - m[12 + i]); return [0, 1, 2].map((k) => +(m[k * 4] * v[0] + m[k * 4 + 1] * v[1] + m[k * 4 + 2] * v[2]).toFixed(2)); };
      out.feet = b.feet.map(inv); out.hips = inv([0, b.hipY, 0].map((v, i) => (i === 1 ? v : e.p[i])))[1];
    }
  }
  if (e) out.rider = { p: at(e.p), yaw: e.yaw, seatHeight: e.state.seatHeight ?? null, activity: b?.activity ?? null, pose: b?.pose ?? null };
  out.others = bodies.filter((k) => k !== body).map((k) => at(c.entities[k].p));
  return out;
}
