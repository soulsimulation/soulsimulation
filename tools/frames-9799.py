# goes-on.test.ts's page with a printing test at its end; runs on any checkout that has that page
import sys
s=open(sys.argv[1]).read().rstrip()
s+="""

test('#9799 PROBE', () => {
  const apart = (a: number, b: number) => Math.abs(Math.atan2(Math.sin(a - b), Math.cos(a - b))), deg = (r: number) => r * 180 / Math.PI;
  for (const back of [true, false]) for (const old of [100, 500, 900]) for (const wide of [90, 135, 179]) {
    const most: number[] = [], late: number[] = [];
    for (let phase = 1; phase <= 10; phase++) {
      const wakes = +(16 + phase * .05).toFixed(2), hold = T0 + Math.round(wakes * S), to = wide * Math.PI / 180;
      try {
        const r = page({ stops: 11.9, wakes, seconds: 19, old, back, calls: [{ at: 0, run: (b) => setCarryHeading((_, t) => ((b.view.newestTo ?? 0) >= hold && t >= hold ? to : null)) }] });
        const F = r.frames.filter((f) => f.now > 14_000 && f.yaw !== null);
        most.push(Math.max(...F.slice(1).map((f, i) => deg(apart(f.yaw!, F[i]!.yaw!)))));
        late.push(Math.max(0, ...F.filter((f) => r.sec(f) >= wakes).map((f) => deg(apart(f.yaw!, to)))));
      } finally { setCarryHeading(null); }
    }
    console.log(`FRAMES back ${back} words ${old} ms old, ${wide} degrees: most in a frame (20 ms) by phase ${most.map((x) => x.toFixed(0)).join(' ')}; off its hold after it, at most ${Math.max(...late).toFixed(0)}`);
  }
});
"""
open('apps/web/src/v2-engine/zz-frames.test.ts','w').write(s)
