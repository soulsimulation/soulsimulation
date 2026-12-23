# goes-on.test.ts's page with a printing test at its end; runs on any checkout that has that page
import sys
s=open(sys.argv[1]).read().rstrip()
s+="""

test('#9799 PROBE', () => {
  const apart = (a: number, b: number) => Math.abs(Math.atan2(Math.sin(a - b), Math.cos(a - b))), deg = (r: number) => r * 180 / Math.PI;
  for (const fresh of [true, false]) for (const late of [0, 200, 400, 600]) for (const wide of [90, 135, 179]) {
    const rows: string[] = [];
    for (let phase = 1; phase <= 10; phase++) {
      const wakes = +(16 + phase * 0.05).toFixed(2), hold = T0 + Math.round(wakes * S), to = wide * Math.PI / 180, heard = (Math.floor(wakes * 2) / 2 + 0.5) * 1000 + 200 + late;
      const word = { t: 'pointer', p: { newest: null, newestTo: null, period: 500_000, anchorWorld: hold - 20_000, anchorWallMs: 0, quietUntil: hold - 20_000, stands: true } } as unknown as M;
      try {
        const r = page({ stops: 11.9, wakes, seconds: 19, late: (end) => (end > wakes ? late : 0), more: fresh ? [{ at: heard - 40, m: word }] : [], calls: [{ at: 0, run: (b) => setCarryHeading((_, t) => ((b.view.newestTo ?? 0) >= hold && t >= hold ? to : null)) }] });
        const F = r.frames.filter((f) => f.now > 14_000 && f.yaw !== null), left = wakes - r.sec(F.findLast((f) => f.now < heard)!);
        const most = Math.max(...F.slice(1).map((f, i) => deg(apart(f.yaw!, F[i]!.yaw!)))), off = Math.max(0, ...F.filter((f) => r.sec(f) >= wakes).map((f) => deg(apart(f.yaw!, to))));
        rows.push(`${most.toFixed(0)}${off > 1 ? '!' : ''}(${(left * 1000).toFixed(0)})`);
      } finally { setCarryHeading(null); }
    }
    console.log(`FRAMES ${fresh ? 'fresh word' : 'old word'}, part ${late} ms late, ${wide} degrees: most in a frame (ms left when heard): ${rows.join(' ')}`);
  }
});
"""
open('apps/web/src/v2-engine/zz-frames.test.ts','w').write(s)
