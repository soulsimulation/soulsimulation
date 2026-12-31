# Capacity bench (`tools/bench/capacity/`)

What measures how much a world, its stream and its page carry, on the new engine with fake minds. Why and how to measure
is in [scaling](../../../docs/architecture/scaling.md); the published runs are in
[capacity](../../../docs/architecture/capacity.md). The agents' side is `v2/tools/bench/stage2a/ladder.sh`.

| What | Measures |
|---|---|
| `viewers/v2.mjs` | A growing swarm of viewers on one served Eden ([below](#viewers-on-one-world-2308-2511-2512)) |
| `viewers/v2-remote.mjs`, started by `v2-remote-modal.py`, reported by `v2-remote-report.mjs` | Readers outside the machine, on a served world's live stream through its CDN ([CDN](../../../docs/operations/cdn.md)) |
| `page/page.mjs` | What a world's page costs in a real browser with 12 to 500 Souls ([testing](../../../docs/testing.md)) |
| `profiles/` | The shared load shapes, read by the driver of the new engine and by its benches |

`meetup/` holds only what the load shapes and the viewers bench still use. `viewers/viewers.mjs`, the timed run's command
`viewers`, starts a world of the old engine, which no longer runs; only its `--stub` arm needs no world.

## Load shapes (`profiles/shapes.json`, #2556)

One shared, seeded description of uneven load, so every scaling measurement runs an even arm and an uneven one and
two runs of the same shape replay the same load. The numbers are in [`profiles/shapes.json`](profiles/shapes.json),
each with its source or marked as an estimate; they are judgement, not data, and change there with evidence, never
in a bench. [`profiles/shapes.mjs`](profiles/shapes.mjs) turns a shape, a count of joined Souls, a window and a seed
into a schedule:

```js
import { schedule, describe } from './profiles/shapes.mjs';
const s = schedule('event', 100, 600, seed);   // 'uniform' takes { actSec } as a fifth argument (--act-sec)
// s.agents[i] = { arrive, leave, stays: [[from, to)], acts: [{ at, kind, place, pick, crowd? }] }, seconds from the start
console.log(describe(s.summary, 'event'));      // what was offered: acts a second, busiest tenth, largest burst, arrivals
```

| shape | present | rate per agent | in time | arriving and leaving | crowds | place | mix |
|---|---|---|---|---|---|---|---|
| `uniform` | all | equal (`--act-sec`) | today's paced loop | all from the start | none | spread | the paced loop's |
| `everyday` | 25 % | log-normal, median 1 per 30 s, capped at 1 per 2 s | runs of 1–4 acts 2–4 s apart, then a pause | from the start | none | spread | the paced loop's |
| `event` | 80 % | the same | the same | half ramp in over 2 min; every 5 min a tenth leave and others return | 30 % of those present act within 2 s, every 45–120 s | 60 % of walks near one named place | social: speech, gestures, sitting, short walks |

The schedule is open loop: an act is due at its time whether or not the last one was answered, so a bench reports
achieved against intended (`summary.perS` is the intended count for each second). `kind` is a kind of
`meetup/client-soul.mjs` `catalogIds` (`walk`, `sit`, `sit-ground`, `read`, `eat`, `play-music`, `gesture`) or `say`
(speech, sent to `SAY_PATH` with `sayBody`); `place` is `spread` (a walk target around the map), `gathered` (a walk
target within `place.radiusM` of the bench's one named place) or null; `pick` chooses among the bench's ids for that
kind. Agents' rates are stratified over the log-normal, so every seed carries the whole tail. At 100 joined Souls over
10 minutes (seeds 1–40) `event` offers about 5.4 acts a second, the busiest tenth of present agents make 43 % of them
and the largest one-second burst is 4.6 times the mean; `everyday` offers about 1.7. The `viewers` section gives
arrival rate, waves and a heavy-tailed stay (median 60 s) for the viewer benches.

## Viewers on one world (#2308, #2511, #2512)

`viewers/v2.mjs` (#4018) puts a growing swarm of anonymous viewers on a served v2 Eden: `worldd seed` and `worldd serve`, `gatewayd`, and the
viewers' origin (`v2/tools/origin/origin.mjs`) under its unit's 256 MB, Souls walking through the gateway, and viewers
that read the stream files as the page's worker does. It climbs 100 to 5,000 viewers, each step a join wave with slow
readers, and judges each step by the bars in `viewers/v2-stats.mjs`. Its file header gives the command.
